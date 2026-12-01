use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use mineraproof_messenger_service::normalize_body;
use mineraproof_trust_core::{
    Envelope, canonicalize, decrypt_aes256_gcm, encrypt_aes256_gcm, sha256_hex,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Acquire, Row, postgres::PgRow};
use uuid::Uuid;

use super::{ALL_ROLES, ApiError, AppState, AuthContext, UserRole, auth, authorize, postgres};

const MAX_PDF_BYTES: usize = 50 * 1024 * 1024;

pub(crate) async fn qr_trust(
    State(state): State<AppState>,
    Path((lot_code, revision)): Path<(String, i32)>,
) -> Result<Json<Value>, ApiError> {
    if revision < 0 || lot_code.len() > 64 {
        return Err(ApiError::bad_request("INVALID_QR_LOCATOR"));
    }
    let row = sqlx::query(
        r#"select l.lot_code,l.mv_license,l.status::text as lot_status,
                  r.rev_num,r.jcs_sha256::text as revision_sha256,r.state::text as revision_state,
                  r.signer_user_id,r.signer_device_id,r.signer_pubkey_ed25519,
                  d.registered_at,d.revoked_at
           from public.lots l
           join public.lot_revisions r on r.lot_id=l.id
           left join public.user_device_keys d
             on d.user_id=r.signer_user_id and d.device_id=r.signer_device_id
           where l.lot_code=$1 and r.rev_num=$2"#,
    )
    .bind(&lot_code)
    .bind(revision)
    .fetch_optional(require_pool(&state)?)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("QR_TRUST_RECORD_NOT_FOUND"))?;
    let public_key: Option<String> = row
        .try_get("signer_pubkey_ed25519")
        .map_err(ApiError::internal)?;
    let public_key = public_key.ok_or_else(|| ApiError::not_found("QR_SIGNER_NOT_RECORDED"))?;
    let revision_sha256: String = row.try_get("revision_sha256").map_err(ApiError::internal)?;
    let key_fingerprint = sha256_hex(public_key.as_bytes());
    Ok(Json(json!({
        "lot_code":row.try_get::<String,_>("lot_code").map_err(ApiError::internal)?,
        "mv_license":row.try_get::<String,_>("mv_license").map_err(ApiError::internal)?,
        "revision":row.try_get::<i32,_>("rev_num").map_err(ApiError::internal)?,
        "revision_sha256":revision_sha256,
        "sha256_prefix16":&revision_sha256[..32],
        "lot_status":row.try_get::<String,_>("lot_status").map_err(ApiError::internal)?,
        "revision_state":row.try_get::<String,_>("revision_state").map_err(ApiError::internal)?,
        "signer_user_id":row.try_get::<Uuid,_>("signer_user_id").map_err(ApiError::internal)?,
        "signer_device_id":row.try_get::<Uuid,_>("signer_device_id").map_err(ApiError::internal)?,
        "public_key_ed25519":public_key,
        "key_fingerprint_sha256":key_fingerprint,
        "key_registered_at":row.try_get::<Option<chrono::DateTime<chrono::Utc>>,_>("registered_at").map_err(ApiError::internal)?,
        "key_revoked_at":row.try_get::<Option<chrono::DateTime<chrono::Utc>>,_>("revoked_at").map_err(ApiError::internal)?,
    })))
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct WeighbridgeCsvRequest {
    csv_text: String,
    #[serde(default)]
    inspect_headers: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    column_map: Option<BTreeMap<String, String>>,
    #[serde(default)]
    include_review_rows: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    row_edits: BTreeMap<u32, BTreeMap<String, String>>,
}

pub(crate) async fn validate_weighbridge_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<WeighbridgeCsvRequest>,
) -> Result<Json<Value>, ApiError> {
    authorize(
        &headers,
        &state,
        &[UserRole::MineOperator, UserRole::SecurityAdmin],
    )?;
    if request.csv_text.len() > 5 * 1024 * 1024 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "CSV_TOO_LARGE",
            Value::Null,
        ));
    }
    let parser_url = state.config.doc_parser_url.as_deref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DOC_PARSER_NOT_CONFIGURED",
            Value::Null,
        )
    })?;
    let response = reqwest::Client::new()
        .post(format!(
            "{}/internal/validate-weighbridge-csv",
            parser_url.trim_end_matches('/')
        ))
        .json(&request)
        .send()
        .await
        .map_err(ApiError::internal)?;
    let status = response.status();
    let body: Value = response.json().await.map_err(ApiError::internal)?;
    if !status.is_success() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CSV_VALIDATION_FAILED",
            body,
        ));
    }
    Ok(Json(body))
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct WeighbridgeRow {
    ticket_no: String,
    truck_plate: String,
    gross_kg: String,
    tare_kg: String,
    net_kg: String,
    weighed_at_utc: chrono::DateTime<chrono::Utc>,
    mv_license: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WeighbridgeImportRequest {
    batch_id: Uuid,
    lot_id: Uuid,
    rows: Vec<WeighbridgeRow>,
}

pub(crate) async fn import_weighbridge_rows(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<WeighbridgeImportRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    if request.batch_id.is_nil() || request.lot_id.is_nil() {
        return Err(ApiError::unprocessable("INVALID_WEIGHBRIDGE_BATCH_BINDING"));
    }
    if request.rows.is_empty() || request.rows.len() > 5000 {
        return Err(ApiError::unprocessable("INVALID_WEIGHBRIDGE_BATCH_SIZE"));
    }
    for row in &request.rows {
        validate_weighbridge_row(row)?;
    }
    let batch_payload = serde_json::to_value(&request).map_err(ApiError::internal)?;
    let batch_hash = sha256_hex(&canonicalize(&batch_payload).map_err(ApiError::internal)?);
    let pool = require_pool(&state)?;
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let actor_org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let lot_id = request.lot_id;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    sqlx::query_scalar::<_, Uuid>(
        r#"select u.id from public.users u
           join public.user_roles r on r.user_id=u.id
           where u.id=$1 and u.org_id=$2 and u.is_active and r.role='MINE_OPERATOR'
           for share of u,r"#,
    )
    .bind(actor_id)
    .bind(actor_org)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::forbidden("ACTIVE_MINE_OPERATOR_REQUIRED"))?;

    // A same-operator retry or reuse of a batch UUID must serialize even if
    // it asserts a different lot. The receipt itself remains immutable.
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended($1::text || ':' || $2::text, 884510387))",
    )
    .bind(actor_id.to_string())
    .bind(request.batch_id.to_string())
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let mv_license = sqlx::query_scalar::<_, String>(
        "select mv_license from public.lots where id=$1 and org_id=$2 for share",
    )
    .bind(lot_id)
    .bind(actor_org)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::forbidden("LOT_NOT_OWNED"))?;
    if let Some((stored_lot_id, stored_hash, imported, duplicates)) =
        sqlx::query_as::<_, (Uuid, String, i32, i32)>(
            r#"select lot_id,batch_jcs_sha256::text,imported,duplicates
               from public.weighbridge_import_batches where submitted_by=$1 and batch_id=$2"#,
        )
        .bind(actor_id)
        .bind(request.batch_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(ApiError::internal)?
    {
        if stored_lot_id != lot_id || stored_hash != batch_hash {
            return Err(ApiError::conflict("IDEMPOTENCY_PAYLOAD_MISMATCH"));
        }
        tx.commit().await.map_err(ApiError::internal)?;
        return Ok(weighbridge_receipt(
            StatusCode::OK,
            request.batch_id,
            lot_id,
            imported,
            duplicates,
            &batch_hash,
        ));
    }
    if request.rows.iter().any(|row| row.mv_license != mv_license) {
        return Err(ApiError::unprocessable("WEIGHBRIDGE_LICENSE_MISMATCH"));
    }

    let mut imported = 0_i32;
    let mut duplicates = 0_i32;
    let mut ordered_rows: Vec<_> = request.rows.iter().collect();
    // Different batch IDs can overlap on tickets; acquire them in a single
    // deterministic order without changing the originally hashed batch order.
    ordered_rows.sort_by(|a, b| {
        (a.ticket_no.trim(), a.weighed_at_utc).cmp(&(b.ticket_no.trim(), b.weighed_at_utc))
    });
    for row in ordered_rows {
        let source = serde_json::to_value(row).map_err(ApiError::internal)?;
        let legacy_hash = sha256_hex(&canonicalize(&source).map_err(ApiError::internal)?);
        let bound_source = json!({"lot_id":lot_id,"row":source});
        let source_hash = sha256_hex(&canonicalize(&bound_source).map_err(ApiError::internal)?);
        let result = sqlx::query(
            r#"insert into public.weighbridge_events
               (batch_id,lot_id,org_id,submitted_by,ticket_no,truck_plate,gross_kg,tare_kg,
                net_kg,weighed_at_utc,mv_license,source_jcs_sha256)
               values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
               on conflict (org_id,ticket_no,weighed_at_utc) do nothing"#,
        )
        .bind(request.batch_id)
        .bind(lot_id)
        .bind(actor_org)
        .bind(actor_id)
        .bind(row.ticket_no.trim())
        .bind(row.truck_plate.trim().to_uppercase())
        .bind(&row.gross_kg)
        .bind(&row.tare_kg)
        .bind(&row.net_kg)
        .bind(row.weighed_at_utc)
        .bind(&mv_license)
        .bind(&source_hash)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        if result.rows_affected() == 1 {
            imported += 1;
        } else {
            let (stored_lot_id, stored_hash): (Uuid, String) = sqlx::query_as(
                r#"select lot_id,source_jcs_sha256::text from public.weighbridge_events
                   where org_id=$1 and ticket_no=$2 and weighed_at_utc=$3"#,
            )
            .bind(actor_org)
            .bind(row.ticket_no.trim())
            .bind(row.weighed_at_utc)
            .fetch_one(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
            if stored_lot_id != lot_id || (stored_hash != source_hash && stored_hash != legacy_hash)
            {
                return Err(ApiError::conflict("IDEMPOTENCY_PAYLOAD_MISMATCH"));
            }
            duplicates += 1;
        }
    }
    sqlx::query(
        r#"insert into public.weighbridge_import_batches
           (submitted_by,batch_id,lot_id,org_id,mv_license,batch_jcs_sha256,imported,duplicates)
           values ($1,$2,$3,$4,$5,$6,$7,$8)"#,
    )
    .bind(actor_id)
    .bind(request.batch_id)
    .bind(lot_id)
    .bind(actor_org)
    .bind(&mv_license)
    .bind(&batch_hash)
    .bind(imported)
    .bind(duplicates)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "WEIGHBRIDGE_BATCH_IMPORTED",
        Some(lot_id),
        None,
        "TAURI_DESKTOP",
        &batch_hash,
        false,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(weighbridge_receipt(
        StatusCode::CREATED,
        request.batch_id,
        lot_id,
        imported,
        duplicates,
        &batch_hash,
    ))
}

fn weighbridge_receipt(
    status: StatusCode,
    batch_id: Uuid,
    lot_id: Uuid,
    imported: i32,
    duplicates: i32,
    batch_hash: &str,
) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "batch_id":batch_id,
            "lot_id":lot_id,
            "imported":imported,
            "duplicates":duplicates,
            "lot_ids":[lot_id],
            "batch_jcs_sha256":batch_hash,
        })),
    )
}

fn validate_weighbridge_row(row: &WeighbridgeRow) -> Result<(), ApiError> {
    let gross = parse_kg_milli(&row.gross_kg);
    let tare = parse_kg_milli(&row.tare_kg);
    let net = parse_kg_milli(&row.net_kg);
    if row.ticket_no.trim().is_empty()
        || row.ticket_no.len() > 64
        || !(4..=16).contains(&row.truck_plate.trim().chars().count())
        || !row.mv_license.starts_with("MV-")
        || !row.mv_license[3..]
            .chars()
            .all(|character| character.is_ascii_digit())
        || row.mv_license.len() < 7
        || !gross.is_some_and(|value| value > 0)
        || tare.is_none()
        || !net.is_some_and(|value| value > 0)
        || gross
            .zip(tare)
            .zip(net)
            .is_none_or(|((gross, tare), net)| gross <= tare || ((gross - tare) - net).abs() > 1000)
    {
        return Err(ApiError::unprocessable("INVALID_WEIGHBRIDGE_ROW"));
    }
    Ok(())
}

fn parse_kg_milli(value: &str) -> Option<i128> {
    if value.is_empty() || value.starts_with('+') || value.starts_with('-') {
        return None;
    }
    let mut parts = value.split('.');
    let whole = parts.next()?;
    let fraction = parts.next();
    if parts.next().is_some()
        || whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
    {
        return None;
    }
    let fraction = fraction.unwrap_or("");
    if (value.contains('.') && fraction.is_empty())
        || fraction.len() > 3
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<i128>().ok()?;
    let fractional = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i128>().ok()? * 10_i128.pow((3 - fraction.len()) as u32)
    };
    whole.checked_mul(1000)?.checked_add(fractional)
}

#[derive(Debug, Deserialize)]
pub(crate) struct ContractRequest {
    contract_ref_code: String,
    buyer_org_id: Uuid,
    terms_enc: String,
    terms_jcs_sha256: String,
    milestones: Vec<MilestoneRequest>,
    party_sig: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct MilestoneRequest {
    milestone_code: String,
    assigned_role: String,
    assigned_user_id: Option<Uuid>,
    due_at_utc: Option<chrono::DateTime<chrono::Utc>>,
}

pub(crate) async fn create_contract(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ContractRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    let pool = require_pool(&state)?;
    let contract_ref_code = request.contract_ref_code.trim().to_owned();
    if request.party_sig.trim().is_empty()
        || !is_sha256(&request.terms_jcs_sha256)
        || contract_ref_code.is_empty()
        || contract_ref_code != request.contract_ref_code
        || request.milestones.len() != 5
    {
        return Err(ApiError::unprocessable("INVALID_CONTRACT"));
    }
    for milestone in &request.milestones {
        validate_milestone(milestone)?;
    }
    let required = [
        "LOT_SEALED",
        "GPS_TRANSIT_VERIFIED",
        "IREC_ATTACHED",
        "ASSAY_SIGNED",
        "EXPORT_GATE_CLEARED",
    ];
    if required.iter().any(|code| {
        request
            .milestones
            .iter()
            .filter(|milestone| milestone.milestone_code == *code)
            .count()
            != 1
    }) {
        return Err(ApiError::unprocessable("REQUIRED_MILESTONES_MISSING"));
    }
    let terms_jcs = STANDARD
        .decode(&request.terms_enc)
        .map_err(|_| ApiError::unprocessable("INVALID_TERMS_ENCODING"))?;
    if terms_jcs.is_empty() {
        return Err(ApiError::unprocessable("EMPTY_CONTRACT_TERMS"));
    }
    let terms_value: Value = serde_json::from_slice(&terms_jcs)
        .map_err(|_| ApiError::unprocessable("INVALID_CONTRACT_TERMS_JSON"))?;
    let canonical_terms = canonicalize(&terms_value)
        .map_err(|_| ApiError::unprocessable("INVALID_CONTRACT_TERMS_JSON"))?;
    if canonical_terms != terms_jcs || sha256_hex(&canonical_terms) != request.terms_jcs_sha256 {
        return Err(ApiError::unprocessable("CONTRACT_TERMS_HASH_MISMATCH"));
    }
    let signature_payload = json!({
        "lot_id":lot_id,
        "contract_ref_code":contract_ref_code,
        "buyer_org_id":request.buyer_org_id,
        "terms_jcs_sha256":request.terms_jcs_sha256,
    });
    postgres::verify_actor_signature(pool, &auth, &signature_payload, &request.party_sig).await?;
    let kms_kek = state
        .config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let terms_aad = json!({
        "lot_id":lot_id,
        "contract_ref_code":contract_ref_code,
        "buyer_org_id":request.buyer_org_id,
        "kind":"CONTRACT_TERMS",
    });
    let terms_envelope =
        encrypt_aes256_gcm(&canonical_terms, kms_kek, &terms_aad).map_err(ApiError::internal)?;
    let mut terms = terms_envelope.nonce.to_vec();
    terms.extend_from_slice(&terms_envelope.ciphertext);
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let actor_org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let seller_org: Uuid = sqlx::query_scalar("select org_id from public.lots where id=$1")
        .bind(lot_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    if actor_org != seller_org {
        return Err(ApiError::forbidden("CONTRACT_PARTY_MISMATCH"));
    }
    let buyer_exists: bool = sqlx::query_scalar(
        "select exists(select 1 from public.organizations where id=$1 and org_type='BUYER_CUSTOMS')",
    )
    .bind(request.buyer_org_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    if !buyer_exists {
        return Err(ApiError::unprocessable("INVALID_BUYER_ORG"));
    }
    let contract_id = Uuid::new_v4();
    let insert = sqlx::query(
        r#"insert into public.lot_contracts
           (id,lot_id,contract_ref_code,seller_org_id,buyer_org_id,terms_enc,
            terms_jcs_sha256,seller_sig,buyer_sig,status)
            values ($1,$2,$3,$4,$5,$6,$7,$8,$9,'DRAFT')"#,
    )
    .bind(contract_id)
    .bind(lot_id)
    .bind(&contract_ref_code)
    .bind(seller_org)
    .bind(request.buyer_org_id)
    .bind(terms)
    .bind(&request.terms_jcs_sha256)
    .bind(&request.party_sig)
    .bind(Option::<&str>::None)
    .execute(&mut *tx)
    .await;
    if let Err(error) = insert {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            return Err(ApiError::conflict("CONTRACT_EXISTS"));
        }
        return Err(ApiError::internal(error));
    }
    for milestone in &request.milestones {
        if let Some(assigned_user_id) = milestone.assigned_user_id {
            let assigned_user_valid: bool = sqlx::query_scalar(
                r#"select exists(
                     select 1 from public.users u
                     join public.user_roles r on r.user_id=u.id
                     where u.id=$1 and u.is_active and r.role::text=$2
                   )"#,
            )
            .bind(assigned_user_id)
            .bind(&milestone.assigned_role)
            .fetch_one(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
            if !assigned_user_valid {
                return Err(ApiError::unprocessable("INVALID_MILESTONE_ASSIGNEE"));
            }
        }
        sqlx::query(
            r#"insert into public.contract_milestones
               (contract_id,lot_id,assigned_role,assigned_user_id,milestone_code,due_at_utc,status)
               values ($1,$2,cast($3 as public.app_role),$4,$5,$6,'PENDING')"#,
        )
        .bind(contract_id)
        .bind(lot_id)
        .bind(&milestone.assigned_role)
        .bind(milestone.assigned_user_id)
        .bind(&milestone.milestone_code)
        .bind(milestone.due_at_utc)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    }
    sqlx::query(
        r#"update public.contract_milestones
           set status='COMPLETED',completed_at_utc=now(),evidence_sig_hash=$2
           where contract_id=$1 and milestone_code='LOT_SEALED'"#,
    )
    .bind(contract_id)
    .bind(sha256_hex(request.party_sig.as_bytes()))
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "CONTRACT_CREATED",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &request.terms_jcs_sha256,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "contract_id":contract_id,
            "status":"DRAFT",
            "milestones_created":request.milestones.len(),
        })),
    ))
}

#[derive(Debug, Deserialize)]
pub(crate) struct BuyerSignContractRequest {
    buyer_sig: String,
}

pub(crate) async fn buyer_sign_contract(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<BuyerSignContractRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::CustomsBuyer])?;
    let pool = require_pool(&state)?;
    let actor_org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        r#"select contract_ref_code,buyer_org_id,terms_jcs_sha256::text,buyer_sig,status
           from public.lot_contracts where lot_id=$1 for update"#,
    )
    .bind(lot_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("CONTRACT_NOT_FOUND"))?;
    let buyer_org_id: Uuid = row.try_get("buyer_org_id").map_err(ApiError::internal)?;
    if buyer_org_id != actor_org {
        return Err(ApiError::forbidden("CONTRACT_PARTY_MISMATCH"));
    }
    if row
        .try_get::<Option<String>, _>("buyer_sig")
        .map_err(ApiError::internal)?
        .is_some()
    {
        return Err(ApiError::conflict("CONTRACT_ALREADY_SIGNED"));
    }
    let payload = json!({
        "lot_id":lot_id,
        "contract_ref_code":row.try_get::<String,_>("contract_ref_code").map_err(ApiError::internal)?,
        "buyer_org_id":buyer_org_id,
        "terms_jcs_sha256":row.try_get::<String,_>("terms_jcs_sha256").map_err(ApiError::internal)?,
    });
    postgres::verify_actor_signature(pool, &auth, &payload, &request.buyer_sig).await?;
    sqlx::query("update public.lot_contracts set buyer_sig=$2,status='ACTIVE' where lot_id=$1")
        .bind(lot_id)
        .bind(&request.buyer_sig)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "CONTRACT_BUYER_SIGNED",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(json!({"lot_id":lot_id,"status":"ACTIVE"})))
}

pub(crate) async fn get_contract(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &ALL_ROLES)?;
    let pool = require_pool(&state)?;
    postgres::assert_lot_access(pool, lot_id, &auth).await?;
    let row = sqlx::query(
        r#"select id,contract_ref_code,seller_org_id,buyer_org_id,
                  terms_enc,terms_jcs_sha256::text,
                  status,created_at
           from public.lot_contracts where lot_id=$1"#,
    )
    .bind(lot_id)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("CONTRACT_NOT_FOUND"))?;
    let seller: Uuid = row.try_get("seller_org_id").map_err(ApiError::internal)?;
    let buyer: Uuid = row.try_get("buyer_org_id").map_err(ApiError::internal)?;
    let actor_org = Uuid::parse_str(&auth.org_id).ok();
    if matches!(auth.role, UserRole::MineOperator | UserRole::CustomsBuyer)
        && actor_org != Some(seller)
        && actor_org != Some(buyer)
    {
        return Err(ApiError::forbidden("CONTRACT_NOT_VISIBLE"));
    }
    let milestones = sqlx::query(
        r#"select id,assigned_role::text as assigned_role,assigned_user_id,milestone_code,
                  due_at_utc,completed_at_utc,status
           from public.contract_milestones where contract_id=$1 order by milestone_code"#,
    )
    .bind(row.try_get::<Uuid, _>("id").map_err(ApiError::internal)?)
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?
    .into_iter()
    .map(milestone_json)
    .collect::<Result<Vec<_>, _>>()?;
    let mut response = json!({
        "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
        "contract_ref_code":row.try_get::<String,_>("contract_ref_code").map_err(ApiError::internal)?,
        "seller_org_id":seller,
        "buyer_org_id":buyer,
        "terms_jcs_sha256":row.try_get::<String,_>("terms_jcs_sha256").map_err(ApiError::internal)?,
        "status":row.try_get::<String,_>("status").map_err(ApiError::internal)?,
        "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
        "milestones":milestones,
    });
    if auth.role == UserRole::SecurityAdmin || actor_org == Some(seller) || actor_org == Some(buyer)
    {
        let bytes: Vec<u8> = row.try_get("terms_enc").map_err(ApiError::internal)?;
        if bytes.len() < 13 {
            return Err(ApiError::internal("invalid encrypted contract terms"));
        }
        let envelope = Envelope {
            nonce: bytes[..12]
                .try_into()
                .map_err(|_| ApiError::internal("invalid contract terms nonce"))?,
            ciphertext: bytes[12..].to_vec(),
        };
        let aad = json!({
            "lot_id":lot_id,
            "contract_ref_code":row.try_get::<String,_>("contract_ref_code").map_err(ApiError::internal)?,
            "buyer_org_id":buyer,
            "kind":"CONTRACT_TERMS",
        });
        let plaintext = decrypt_aes256_gcm(
            &envelope,
            state
                .config
                .kms_kek
                .as_ref()
                .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?,
            &aad,
        )
        .map_err(ApiError::internal)?;
        response["terms"] = serde_json::from_slice(&plaintext)
            .map_err(|_| ApiError::internal("invalid contract terms plaintext"))?;
    }
    Ok(Json(response))
}

#[derive(Debug, Deserialize)]
pub(crate) struct EnergyRequest {
    irec_cert_id: String,
    mwh_redeemed: String,
    scope2_tco2_per_t: String,
    energy_sig: String,
}

pub(crate) async fn attach_energy(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<EnergyRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::EnergyProvider])?;
    let pool = require_pool(&state)?;
    postgres::assert_milestone_assignment(pool, lot_id, &auth, "IREC_ATTACHED").await?;
    positive_decimal(&request.mwh_redeemed, "INVALID_MWH")?;
    nonnegative_decimal(&request.scope2_tco2_per_t, "INVALID_SCOPE2")?;
    if request.irec_cert_id.trim().is_empty() {
        return Err(ApiError::unprocessable("INVALID_IREC_CERT"));
    }
    let payload = json!({
        "event":"IREC_ATTACHED",
        "lot_id":lot_id,
        "irec_cert_id":request.irec_cert_id,
        "mwh_redeemed":request.mwh_redeemed,
        "scope2_tco2_per_t":request.scope2_tco2_per_t,
    });
    Ok(Json(
        postgres::append_domain_revision(
            pool,
            &state.config,
            &auth,
            lot_id,
            &payload,
            &request.energy_sig,
            "energy",
            "IREC_ATTACHED",
            "WEB_PORTAL",
            None,
        )
        .await?,
    ))
}

#[derive(Deserialize)]
pub(crate) struct ComplianceRequest {
    question: String,
}

pub(crate) async fn compliance_question(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ComplianceRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[
            UserRole::MineOperator,
            UserRole::LabAuditor,
            UserRole::CustomsBuyer,
        ],
    )?;
    let question = request.question.trim();
    if !(3..=2000).contains(&question.chars().count()) {
        return Err(ApiError::unprocessable("INVALID_COMPLIANCE_QUESTION"));
    }
    let pool = require_pool(&state)?;
    let lot = postgres::get_lot(pool, lot_id, &auth).await?;
    let snapshot = json!({
        "status": lot["status"],
        "effective_revision": lot["effective_revision"],
        "completed_milestones": lot["completed_milestones"],
        "total_milestones": lot["total_milestones"],
        "has_verified_assay": lot["lab_pdf_sha256"].is_string(),
        "has_irec": lot["irec_cert_id"].is_string(),
        "has_anchor": lot["anchor_tx_hash"].is_string(),
        "is_synthetic": lot["is_synthetic"],
    });
    let ai_url = state.config.ai_assistant_url.as_deref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "AI_NOT_CONFIGURED",
            Value::Null,
        )
    })?;
    let response = reqwest::Client::new()
        .post(format!(
            "{}/internal/compliance-question",
            ai_url.trim_end_matches('/')
        ))
        .json(&json!({"question": question, "lot_context": snapshot}))
        .timeout(std::time::Duration::from_secs(55))
        .send()
        .await
        .map_err(|_| ApiError::new(StatusCode::BAD_GATEWAY, "AI_UNAVAILABLE", Value::Null))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|_| ApiError::new(StatusCode::BAD_GATEWAY, "INVALID_AI_RESPONSE", Value::Null))?;
    if status == StatusCode::SERVICE_UNAVAILABLE {
        let code = match body["detail"]["code"].as_str() {
            Some("COMPLIANCE_CORPUS_NOT_CONFIGURED") => "COMPLIANCE_CORPUS_NOT_CONFIGURED",
            _ => "AI_NOT_CONFIGURED",
        };
        return Err(ApiError::new(status, code, Value::Null));
    }
    if !status.is_success() {
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "COMPLIANCE_PROVIDER_UNAVAILABLE",
            Value::Null,
        ));
    }
    Ok(Json(body))
}

#[derive(Debug, Deserialize)]
pub(crate) struct AssignEvidenceRequest {
    milestone_code: String,
    assigned_user_id: Uuid,
    assign_sig: String,
}

pub(crate) async fn assign_evidence(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<AssignEvidenceRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    let pool = require_pool(&state)?;
    let owner = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let role = match request.milestone_code.as_str() {
        "ASSAY_SIGNED" => "LAB_AUDITOR",
        "IREC_ATTACHED" => "ENERGY_PROVIDER",
        _ => return Err(ApiError::unprocessable("INVALID_EVIDENCE_MILESTONE")),
    };
    let payload = json!({"lot_id":lot_id,"milestone_code":request.milestone_code,
                         "assigned_user_id":request.assigned_user_id});
    postgres::verify_actor_signature(pool, &auth, &payload, &request.assign_sig).await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let milestone = sqlx::query(
        r#"select m.id,m.status from public.contract_milestones m
           join public.lot_contracts c on c.id=m.contract_id
           join public.lots l on l.id=m.lot_id
           where m.lot_id=$1 and m.milestone_code=$2 and l.org_id=$3
               and c.status in ('DRAFT','ACTIVE') for update of m"#,
    )
    .bind(lot_id)
    .bind(&request.milestone_code)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::forbidden("MILESTONE_NOT_OWNED"))?;
    if milestone
        .try_get::<String, _>("status")
        .map_err(ApiError::internal)?
        == "COMPLETED"
    {
        return Err(ApiError::conflict("MILESTONE_ALREADY_COMPLETED"));
    }
    let eligible: bool = sqlx::query_scalar(
        r#"select exists (select 1 from public.users u join public.user_roles r on r.user_id=u.id
           where u.id=$1 and u.is_active and r.role::text=$2)"#,
    )
    .bind(request.assigned_user_id)
    .bind(role)
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    if !eligible {
        return Err(ApiError::unprocessable("INVALID_EVIDENCE_ASSIGNEE"));
    }
    let id: Uuid = milestone.try_get("id").map_err(ApiError::internal)?;
    sqlx::query("update public.contract_milestones set assigned_user_id=$2 where id=$1")
        .bind(id)
        .bind(request.assigned_user_id)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    let hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    postgres::append_audit(
        &mut tx,
        actor,
        auth.role,
        "EVIDENCE_ASSIGNEE_SET",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(payload))
}

#[derive(Default, Deserialize)]
pub(crate) struct AssayParseQuery {
    #[serde(default)]
    manual: bool,
}

pub(crate) async fn assay_parse(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    Query(query): Query<AssayParseQuery>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::LabAuditor])?;
    let pool = require_pool(&state)?;
    postgres::assert_milestone_assignment(pool, lot_id, &auth, "ASSAY_SIGNED").await?;
    let mut pdf = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::unprocessable("INVALID_MULTIPART"))?
    {
        if field.name() == Some("file") {
            pdf = Some(
                field
                    .bytes()
                    .await
                    .map_err(|_| ApiError::unprocessable("INVALID_PDF_UPLOAD"))?,
            );
            break;
        }
    }
    let pdf = pdf.ok_or_else(|| ApiError::unprocessable("PDF_REQUIRED"))?;
    let pdf_sha256 = sha256_hex(&pdf);
    if let Err(error) = validate_pdf(&pdf) {
        if error.code == "SHADOW_ATTACK_DETECTED" {
            record_tamper_escalation(&state, pool, &auth, lot_id, &pdf_sha256).await?;
        }
        return Err(error);
    }
    let parser_url = state.config.doc_parser_url.as_deref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DOC_PARSER_NOT_CONFIGURED",
            Value::Null,
        )
    })?;
    let parser_part = reqwest::multipart::Part::bytes(pdf.to_vec())
        .file_name("assay.pdf")
        .mime_str("application/pdf")
        .map_err(ApiError::internal)?;
    let parser_response = reqwest::Client::new()
        .post(format!(
            "{}/internal/validate-pdf",
            parser_url.trim_end_matches('/')
        ))
        .multipart(reqwest::multipart::Form::new().part("file", parser_part))
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "DOC_PARSER_UNAVAILABLE",
                Value::Null,
            )
        })?;
    let parser_status = parser_response.status();
    let parser_body: Value = parser_response.json().await.map_err(ApiError::internal)?;
    if !parser_status.is_success() {
        let parser_error = parser_body.to_string();
        if parser_error.contains("SHADOW_ATTACK") || parser_error.contains("BYTE_RANGE") {
            record_tamper_escalation(&state, pool, &auth, lot_id, &pdf_sha256).await?;
        }
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "PDF_VALIDATION_FAILED",
            parser_body,
        ));
    }
    if parser_body.get("sha256").and_then(Value::as_str) != Some(pdf_sha256.as_str()) {
        return Err(ApiError::unprocessable("PDF_VALIDATION_HASH_MISMATCH"));
    }
    let (extracted_fields, box_2d) = if query.manual {
        (Vec::new(), Vec::new())
    } else {
        let ai_url = state.config.ai_assistant_url.as_deref().ok_or_else(|| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "AI_NOT_CONFIGURED",
                Value::Null,
            )
        })?;
        let part = reqwest::multipart::Part::bytes(pdf.to_vec())
            .file_name("assay.pdf")
            .mime_str("application/pdf")
            .map_err(ApiError::internal)?;
        let ai_response = reqwest::Client::new()
            .post(format!(
                "{}/internal/extract-assay",
                ai_url.trim_end_matches('/')
            ))
            .multipart(reqwest::multipart::Form::new().part("file", part))
            .timeout(std::time::Duration::from_secs(65))
            .send()
            .await
            .map_err(|_| {
                ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "AI_EXTRACTION_UNAVAILABLE",
                    Value::Null,
                )
            })?;
        if !ai_response.status().is_success() {
            return Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "AI_EXTRACTION_UNAVAILABLE",
                json!({"upstream_status":ai_response.status().as_u16()}),
            ));
        }
        let ai_body: Value = ai_response.json().await.map_err(|_| {
            ApiError::new(StatusCode::BAD_GATEWAY, "INVALID_AI_RESPONSE", Value::Null)
        })?;
        if ai_body.get("pdf_sha256").and_then(Value::as_str) != Some(pdf_sha256.as_str()) {
            return Err(ApiError::unprocessable("AI_PDF_HASH_MISMATCH"));
        }
        let extracted_fields = ai_body
            .get("extracted_fields")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| ApiError::unprocessable("INVALID_AI_RESPONSE"))?;
        let box_2d = ai_body
            .get("box_2d")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| ApiError::unprocessable("INVALID_AI_RESPONSE"))?;
        (extracted_fields, box_2d)
    };
    let approved = json!({"extracted_fields":extracted_fields,"box_2d":box_2d});
    let approved_json_sha256 = sha256_hex(&canonicalize(&approved).map_err(ApiError::internal)?);
    let draft_id = Uuid::new_v4();
    sqlx::query(
        r#"insert into public.assay_drafts
           (id,lot_id,created_by,pdf_sha256,approved_json_sha256,extracted_fields,box_2d)
           values ($1,$2,$3,$4,$5,$6,$7)"#,
    )
    .bind(draft_id)
    .bind(lot_id)
    .bind(postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?)
    .bind(&pdf_sha256)
    .bind(&approved_json_sha256)
    .bind(json!(extracted_fields))
    .bind(json!(box_2d))
    .execute(pool)
    .await
    .map_err(ApiError::internal)?;
    Ok(Json(json!({
        "draft_id":draft_id,
        "pdf_sha256":pdf_sha256,
        "approved_json_sha256":approved_json_sha256,
        "extracted_fields":extracted_fields,
        "box_2d":box_2d,
        "manual":query.manual,
    })))
}

async fn record_tamper_escalation(
    state: &AppState,
    pool: &sqlx::PgPool,
    auth: &super::AuthContext,
    lot_id: Uuid,
    pdf_sha256: &str,
) -> Result<(), ApiError> {
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    postgres::enqueue_escalation(&mut tx, &state.config, lot_id, "TAMPER_DETECTED").await?;
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "TAMPER_DETECTED",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        pdf_sha256,
        false,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)
}

#[derive(Debug, Deserialize)]
pub(crate) struct AssaySignRequest {
    draft_id: Uuid,
    approved_json_sha256: String,
    approved_fields: Value,
    box_2d: Value,
    lab_sig: String,
}

pub(crate) async fn assay_sign(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<AssaySignRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::LabAuditor])?;
    let pool = require_pool(&state)?;
    postgres::assert_milestone_assignment(pool, lot_id, &auth, "ASSAY_SIGNED").await?;
    let fields = request
        .approved_fields
        .as_array()
        .filter(|items| !items.is_empty() && items.len() <= 500)
        .ok_or_else(|| ApiError::unprocessable("INVALID_APPROVED_FIELDS"))?;
    let boxes = request
        .box_2d
        .as_array()
        .filter(|items| items.len() <= 500)
        .ok_or_else(|| ApiError::unprocessable("INVALID_APPROVED_BOXES"))?;
    let approved = json!({"extracted_fields":fields,"box_2d":boxes});
    let submitted_hash = sha256_hex(&canonicalize(&approved).map_err(ApiError::internal)?);
    if submitted_hash != request.approved_json_sha256 {
        return Err(ApiError::unprocessable("HASH_MISMATCH"));
    }
    let evidence = postgres::AssayEvidence::from_fields(request.draft_id, fields)?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let pdf_hash: String = sqlx::query_scalar(
        "select pdf_sha256::text from public.assay_drafts where id=$1 and lot_id=$2 and created_by=$3 and consumed_at is null",
    )
    .bind(request.draft_id)
    .bind(lot_id)
    .bind(actor)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::conflict("ASSAY_DRAFT_MISSING_OR_CONSUMED"))?;
    let payload = json!({
        "event":"ASSAY_SIGNED",
        "lot_id":lot_id,
        "draft_id":request.draft_id,
        "lab_pdf_sha256":pdf_hash,
        "approved_json_sha256":request.approved_json_sha256,
        "extracted_fields":fields,
        "box_2d":boxes,
    });
    let response = postgres::append_domain_revision(
        pool,
        &state.config,
        &auth,
        lot_id,
        &payload,
        &request.lab_sig,
        "lab",
        "ASSAY_SIGNED",
        "WEB_PORTAL",
        Some(&evidence),
    )
    .await?;
    Ok(Json(response))
}

pub(crate) async fn export_gate_review(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::CustomsBuyer])?;
    let pool = require_pool(&state)?;
    let buyer_org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let row = sqlx::query(
        r#"select l.effective_revision,l.status::text,r.jcs_sha256::text as revision_sha256,
                  r.lab_pdf_sha256::text as assay_sha256
           from public.lots l
           join public.lot_contracts c on c.lot_id=l.id and c.buyer_org_id=$2
           join public.lot_revisions r on r.lot_id=l.id and r.rev_num=l.effective_revision
           where l.id=$1"#,
    )
    .bind(lot_id)
    .bind(buyer_org)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("EXPORT_REVIEW_NOT_AVAILABLE"))?;
    Ok(Json(json!({
        "effective_revision":row.try_get::<i32,_>("effective_revision").map_err(ApiError::internal)?,
        "revision_sha256":row.try_get::<String,_>("revision_sha256").map_err(ApiError::internal)?,
        "assay_sha256":row.try_get::<Option<String>,_>("assay_sha256").map_err(ApiError::internal)?,
        "status":row.try_get::<String,_>("status").map_err(ApiError::internal)?,
    })))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ExportGateRequest {
    expected_revision: i32,
    expected_revision_sha256: String,
    expected_assay_sha256: String,
    decision: String,
    reason_code: String,
    note: Option<String>,
    buyer_sig: String,
}

pub(crate) async fn export_gate(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ExportGateRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::CustomsBuyer])?;
    if !matches!(request.decision.as_str(), "APPROVE" | "HOLD" | "BLOCK")
        || request.reason_code.trim().is_empty()
        || request.buyer_sig.trim().is_empty()
        || request.expected_revision < 0
        || !is_sha256(&request.expected_revision_sha256)
        || !is_sha256(&request.expected_assay_sha256)
    {
        return Err(ApiError::unprocessable("INVALID_EXPORT_DECISION"));
    }
    let pool = require_pool(&state)?;
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let actor_org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let signature_payload = json!({
        "event":"EXPORT_GATE_DECISION_V2",
        "lot_id":lot_id,
        "expected_revision":request.expected_revision,
        "expected_revision_sha256":request.expected_revision_sha256,
        "expected_assay_sha256":request.expected_assay_sha256,
        "decision":request.decision,
        "reason_code":request.reason_code,
        "note":request.note,
    });
    postgres::verify_actor_signature(pool, &auth, &signature_payload, &request.buyer_sig).await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    sqlx::query_scalar::<_, Uuid>(
        "select l.id from public.lots l join public.lot_contracts c on c.lot_id=l.id where l.id=$1 and c.buyer_org_id=$2 for update of l,c",
    )
    .bind(lot_id).bind(actor_org).fetch_optional(&mut *tx).await.map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::forbidden("CONTRACT_PARTY_MISMATCH"))?;
    let is_block = request.decision == "BLOCK";
    let row = sqlx::query(
        r#"select l.latest_revision,l.effective_revision,l.status::text,
                  r.jcs_sha256::text as revision_sha256,r.lab_pdf_sha256::text as assay_sha256,
                  c.buyer_org_id,c.status as contract_status,
                  (r.energy_sig is not null) as has_energy_sig,
                  exists (
                    select 1 from public.lot_assay_reports a
                    join public.lot_revisions issued
                      on issued.lot_id=a.lot_id and issued.rev_num=a.rev_num
                    where a.lot_id=l.id and issued.rev_num<=r.rev_num
                      and ($2::bool or a.custody_acceptance_seq is not null)
                      and issued.lab_pdf_sha256=r.lab_pdf_sha256 and issued.lab_sig=r.lab_sig
                      and issued.state in ('ANCHORED_EFFECTIVE','SUPERSEDED')
                  ) as has_signed_assay,
                  r.state='ANCHORED_EFFECTIVE' as anchor_is_effective,
                  (select count(*) from public.contract_milestones m
                   where m.contract_id=c.id
                     and m.milestone_code in
                       ('LOT_SEALED','GPS_TRANSIT_VERIFIED','IREC_ATTACHED','ASSAY_SIGNED')
                     and m.status='COMPLETED'
                     and (m.milestone_code <> 'GPS_TRANSIT_VERIFIED' or exists (
                       select 1 from public.gps_route_assessments a
                       join public.gps_route_plans p on p.id=a.route_plan_id
                       where a.assessment_sha256=m.evidence_sig_hash
                         and p.id=l.gps_route_plan_id and p.lot_id=l.id
                         and p.driver_user_id=l.driver_user_id and m.assigned_user_id=l.driver_user_id
                     ))) as completed_required
           from public.lots l
           join public.lot_contracts c on c.lot_id=l.id
           join public.lot_revisions r
             on r.lot_id=l.id and r.rev_num=l.effective_revision
           where l.id=$1"#,
    )
    .bind(lot_id)
    .bind(is_block)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::conflict("EXPORT_PREREQUISITES_MISSING"))?;
    let buyer_org_id: Uuid = row.try_get("buyer_org_id").map_err(ApiError::internal)?;
    if buyer_org_id != actor_org {
        return Err(ApiError::forbidden("CONTRACT_PARTY_MISMATCH"));
    }
    let contract_status: String = row.try_get("contract_status").map_err(ApiError::internal)?;
    let has_energy_sig: bool = row.try_get("has_energy_sig").map_err(ApiError::internal)?;
    let has_signed_assay: bool = row
        .try_get("has_signed_assay")
        .map_err(ApiError::internal)?;
    let anchor_is_effective: bool = row
        .try_get("anchor_is_effective")
        .map_err(ApiError::internal)?;
    let completed_required: i64 = row
        .try_get("completed_required")
        .map_err(ApiError::internal)?;
    let latest: i32 = row.try_get("latest_revision").map_err(ApiError::internal)?;
    let effective: i32 = row
        .try_get("effective_revision")
        .map_err(ApiError::internal)?;
    let status: String = row.try_get("status").map_err(ApiError::internal)?;
    let revision_hash: String = row.try_get("revision_sha256").map_err(ApiError::internal)?;
    let assay_hash: Option<String> = row.try_get("assay_sha256").map_err(ApiError::internal)?;
    if effective != request.expected_revision
        || revision_hash != request.expected_revision_sha256
        || assay_hash.as_deref() != Some(request.expected_assay_sha256.as_str())
    {
        return Err(ApiError::conflict("EXPORT_REVIEW_STALE"));
    }
    let accepts_decision = status == "ANCHORED_EFFECTIVE" || (is_block && status == "DISPUTED");
    // A verified report may need to be blocked precisely because its GPS,
    // energy or custody evidence is now disputed. Only positive decisions
    // require all positive export gates, not a fail-closed BLOCK.
    if !accepts_decision
        || effective != latest
        || contract_status != "ACTIVE"
        || !has_signed_assay
        || !anchor_is_effective
        || (!is_block && (!has_energy_sig || completed_required != 4))
    {
        return Err(ApiError::conflict("LOT_NOT_VERIFIED"));
    }
    let decision_id: Uuid = sqlx::query_scalar(
        r#"insert into public.export_decisions
           (lot_id,rev_num,buyer_user_id,decision,reason_code,note,buyer_sig,signature_version,
            decision_revision_sha256,decision_assay_sha256)
           values ($1,$2,$3,$4,$5,$6,$7,2,$8,$9) returning id"#,
    )
    .bind(lot_id)
    .bind(effective)
    .bind(actor_id)
    .bind(&request.decision)
    .bind(&request.reason_code)
    .bind(&request.note)
    .bind(&request.buyer_sig)
    .bind(&request.expected_revision_sha256)
    .bind(&request.expected_assay_sha256)
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let next_status = match request.decision.as_str() {
        "APPROVE" => "ANCHORED_EFFECTIVE",
        "HOLD" => "DISPUTED",
        _ => "VOIDED",
    };
    let payload_hash = sha256_hex(&canonicalize(&signature_payload).map_err(ApiError::internal)?);
    let mut revocation_anchor_status: Option<String> = None;
    if is_block {
        // Use the opaque decision UUID to salt the commitment, so short reason
        // codes aren't disclosed for dictionary lookup on the public chain.
        let reason_commitment = sha256_hex(
            &canonicalize(&json!({
                "purpose":"MINERAPROOF_CHAIN_VOID_V1",
                "decision_id":decision_id,
                "signed_payload_sha256":payload_hash,
            }))
            .map_err(ApiError::internal)?,
        );
        revocation_anchor_status = Some(
            sqlx::query_scalar(
                r#"insert into public.chain_revocations(lot_id,rev_num,decision_id,reason_sha256)
                   values ($1,$2,$3,$4) returning status"#,
            )
            .bind(lot_id)
            .bind(effective)
            .bind(decision_id)
            .bind(reason_commitment)
            .fetch_one(&mut *tx)
            .await
            .map_err(ApiError::internal)?,
        );
        let revoked = sqlx::query(
            r#"update public.lot_revisions set state='REVOKED'
               where lot_id=$1 and rev_num=$2 and state='ANCHORED_EFFECTIVE'"#,
        )
        .bind(lot_id)
        .bind(effective)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        if revoked.rows_affected() != 1 {
            return Err(ApiError::conflict("EXPORT_REVIEW_STALE"));
        }
    }
    sqlx::query("update public.lots set status=cast($2 as public.lot_status) where id=$1")
        .bind(lot_id)
        .bind(next_status)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    if request.decision == "APPROVE" {
        sqlx::query(
            r#"update public.contract_milestones
               set status='COMPLETED',completed_at_utc=now(),evidence_sig_hash=$2
               where lot_id=$1 and milestone_code='EXPORT_GATE_CLEARED' and status<>'COMPLETED'"#,
        )
        .bind(lot_id)
        .bind(sha256_hex(request.buyer_sig.as_bytes()))
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    }
    if is_block {
        // Transport/notification readiness must not keep an invalid passport
        // live. Isolate alert outbox writes, and audit failures for operators.
        let mut alerts = tx.begin().await.map_err(ApiError::internal)?;
        if postgres::enqueue_escalation(&mut alerts, &state.config, lot_id, "EXPORT_GATE_BLOCK")
            .await
            .is_ok()
        {
            alerts.commit().await.map_err(ApiError::internal)?;
        } else {
            alerts.rollback().await.map_err(ApiError::internal)?;
            postgres::append_audit(
                &mut tx,
                actor_id,
                auth.role,
                "EXPORT_BLOCK_ALERT_QUEUE_FAILED",
                Some(lot_id),
                Some(effective),
                "WEB_PORTAL",
                &payload_hash,
                true,
            )
            .await?;
        }
    }
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        &format!("EXPORT_GATE_{}", request.decision),
        Some(lot_id),
        Some(effective),
        "WEB_PORTAL",
        &payload_hash,
        true,
    )
    .await?;
    let audit_seq: i64 =
        sqlx::query_scalar("select max(seq) from public.audit_logs where chain_id='global'")
            .fetch_one(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(json!({
        "status":next_status,
        "audit_seq":audit_seq,
        "revocation_anchor_status": revocation_anchor_status,
    })))
}

#[derive(Debug, Deserialize)]
pub(crate) struct PullQuery {
    #[serde(default)]
    since_seq: i64,
    limit: Option<i64>,
}

pub(crate) async fn sync_pull(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PullQuery>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &ALL_ROLES)?;
    let pool = require_pool(&state)?;
    let limit = query.limit.unwrap_or(200).clamp(1, 500);
    let actor_id = Uuid::parse_str(&auth.user_id).ok();
    let org_id = Uuid::parse_str(&auth.org_id).ok();
    let rows = sqlx::query(
        r#"select a.seq,a.event_type,a.lot_id,a.rev_num,a.created_at,
                  l.status::text,l.curr_hash::text,l.latest_revision
           from public.audit_logs a
           left join public.lots l on l.id=a.lot_id
           left join public.lot_contracts c on c.lot_id=l.id
           where a.seq>$1 and a.lot_id is not null
             and ($2='SECURITY_ADMIN'
               or ($2='DRIVER' and l.driver_user_id=$3)
               or ($2='MINE_OPERATOR' and l.org_id=$4)
               or ($2='CUSTOMS_BUYER' and c.buyer_org_id=$4)
               or ($2 in ('ENERGY_PROVIDER','LAB_AUDITOR') and exists(
                    select 1 from public.contract_milestones m
                    where m.lot_id=l.id and m.assigned_role::text=$2
                      and m.assigned_user_id=$3
               )))
           order by a.seq limit $5"#,
    )
    .bind(query.since_seq.max(0))
    .bind(role_name(auth.role))
    .bind(actor_id)
    .bind(org_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?;
    let items = rows
        .iter()
        .map(|row| {
            Ok(json!({
                "seq":row.try_get::<i64,_>("seq").map_err(ApiError::internal)?,
                "event_type":row.try_get::<String,_>("event_type").map_err(ApiError::internal)?,
                "lot_id":row.try_get::<Uuid,_>("lot_id").map_err(ApiError::internal)?,
                "revision":row.try_get::<Option<i32>,_>("rev_num").map_err(ApiError::internal)?,
                "lot_status":row.try_get::<String,_>("status").map_err(ApiError::internal)?,
                "curr_hash":row.try_get::<String,_>("curr_hash").map_err(ApiError::internal)?,
                "latest_revision":row.try_get::<i32,_>("latest_revision").map_err(ApiError::internal)?,
                "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
            }))
        })
        .collect::<Result<Vec<Value>, ApiError>>()?;
    let next_seq = items
        .last()
        .and_then(|item| item.get("seq"))
        .and_then(Value::as_i64)
        .unwrap_or(query.since_seq.max(0));
    Ok(Json(json!({"items":items,"next_seq":next_seq})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct AuditVerifyQuery {
    chain_id: Option<String>,
}

pub(crate) async fn audit_verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuditVerifyQuery>,
) -> Result<Json<Value>, ApiError> {
    authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    let all = postgres::audit_logs(require_pool(&state)?).await?;
    let chain_id = query.chain_id.unwrap_or_else(|| "global".to_owned());
    let items: Vec<Value> = all["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["chainId"] == chain_id)
        .cloned()
        .collect();
    let valid = !items.is_empty() && items.iter().all(|item| item["chainStatus"] == "LINKED");
    Ok(Json(
        json!({"chain_id":chain_id,"chain_valid":valid,"items":items}),
    ))
}

pub(crate) async fn audit_export(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[UserRole::SecurityAdmin, UserRole::CustomsBuyer],
    )?;
    let pool = require_pool(&state)?;
    let lot = postgres::get_lot(pool, lot_id, &auth).await?;
    let revisions = sqlx::query(
        r#"select rev_num,prev_jcs_hash::text,jcs_sha256::text,net_weight_t,cu_grade_pct,
                  moisture_pct,irec_cert_id,scope2_tco2_per_t,lab_pdf_sha256::text,
                  mine_sig,energy_sig,lab_sig,anchor_tx_hash,anchor_block,state::text,created_at
           from public.lot_revisions where lot_id=$1 order by rev_num"#,
    )
    .bind(lot_id)
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?
    .into_iter()
    .map(revision_export_json)
    .collect::<Result<Vec<_>, _>>()?;
    let audit = sqlx::query(
        r#"select chain_id,seq,created_at,actor_id,role,event_type,rev_num,source_client,
                  prev_hash::text,curr_hash::text,payload_jcs_sha256::text,sig_valid
           from public.audit_logs where lot_id=$1 order by chain_id,seq"#,
    )
    .bind(lot_id)
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?
    .into_iter()
    .map(audit_export_json)
    .collect::<Result<Vec<_>, _>>()?;
    let bundle = json!({
        "schema":"MineraProof-Audit-Bundle-v1",
        "lot":lot,
        "revisions":revisions,
        "audit_chain":audit,
    });
    let bundle_sha256 = sha256_hex(&canonicalize(&bundle).map_err(ApiError::internal)?);
    Ok(Json(json!({"bundle":bundle,"bundle_sha256":bundle_sha256})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct MessageRequest {
    body: String,
    client_idempotency_key: Uuid,
    attachment_sha256: Option<String>,
}

pub(crate) async fn post_message(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<MessageRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(&headers, &state, &ALL_ROLES)?;
    let body_nfc =
        normalize_body(&request.body).map_err(|_| ApiError::unprocessable("INVALID_MESSAGE"))?;
    if request
        .attachment_sha256
        .as_deref()
        .is_some_and(|hash| !is_sha256(hash))
    {
        return Err(ApiError::unprocessable("INVALID_ATTACHMENT_HASH"));
    }
    let pool = require_pool(&state)?;
    let _ = postgres::get_lot(pool, lot_id, &auth).await?;
    if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
        "select id from public.lot_messages where client_idempotency_key=$1",
    )
    .bind(request.client_idempotency_key)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    {
        return Ok((
            StatusCode::OK,
            Json(json!({"message_id":existing,"cached":true})),
        ));
    }
    let revision: i32 = sqlx::query_scalar("select latest_revision from public.lots where id=$1")
        .bind(lot_id)
        .fetch_one(pool)
        .await
        .map_err(ApiError::internal)?;
    let aad = json!({"lot_id":lot_id,"revision":revision,"kind":"USER"});
    let key = state
        .config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let envelope =
        encrypt_aes256_gcm(body_nfc.as_bytes(), key, &aad).map_err(ApiError::internal)?;
    let mut body_enc = envelope.nonce.to_vec();
    body_enc.extend_from_slice(&envelope.ciphertext);
    let id = Uuid::new_v4();
    sqlx::query(
        r#"insert into public.lot_messages
           (id,lot_id,rev_num,sender_user_id,sender_role,message_type,body_enc,body_sha256,
            attachment_sha256,client_idempotency_key)
           values ($1,$2,$3,$4,$5,'USER',$6,$7,$8,$9)"#,
    )
    .bind(id)
    .bind(lot_id)
    .bind(revision)
    .bind(postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?)
    .bind(role_name(auth.role))
    .bind(body_enc)
    .bind(sha256_hex(body_nfc.as_bytes()))
    .bind(request.attachment_sha256)
    .bind(request.client_idempotency_key)
    .execute(pool)
    .await
    .map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"message_id":id,"cached":false})),
    ))
}

pub(crate) async fn get_messages(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &ALL_ROLES)?;
    let pool = require_pool(&state)?;
    let _ = postgres::get_lot(pool, lot_id, &auth).await?;
    let key = state
        .config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let rows = sqlx::query(
        r#"select id,rev_num,sender_user_id,sender_role,message_type,body_enc,
                  body_sha256::text,attachment_sha256::text,client_idempotency_key,created_at
           from public.lot_messages where lot_id=$1 order by created_at,id limit 500"#,
    )
    .bind(lot_id)
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let revision: i32 = row.try_get("rev_num").map_err(ApiError::internal)?;
        let kind: String = row.try_get("message_type").map_err(ApiError::internal)?;
        let bytes: Vec<u8> = row.try_get("body_enc").map_err(ApiError::internal)?;
        if bytes.len() < 13 {
            return Err(ApiError::internal("invalid encrypted message"));
        }
        let envelope = Envelope {
            nonce: bytes[..12]
                .try_into()
                .map_err(|_| ApiError::internal("invalid message nonce"))?,
            ciphertext: bytes[12..].to_vec(),
        };
        let plaintext = decrypt_aes256_gcm(
            &envelope,
            key,
            &json!({"lot_id":lot_id,"revision":revision,"kind":kind}),
        )
        .map_err(ApiError::internal)?;
        let body = String::from_utf8(plaintext).map_err(ApiError::internal)?;
        items.push(json!({
            "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
            "revision":revision,
            "sender_user_id":row.try_get::<Option<Uuid>,_>("sender_user_id").map_err(ApiError::internal)?,
            "sender_role":row.try_get::<String,_>("sender_role").map_err(ApiError::internal)?,
            "message_type":kind,
            "body":body,
            "body_sha256":row.try_get::<String,_>("body_sha256").map_err(ApiError::internal)?,
            "attachment_sha256":row.try_get::<Option<String>,_>("attachment_sha256").map_err(ApiError::internal)?,
            "client_idempotency_key":row.try_get::<Option<Uuid>,_>("client_idempotency_key").map_err(ApiError::internal)?,
            "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
        }));
    }
    Ok(Json(json!({"items":items})))
}

// Preserve the exact timestamp text in the signed payload; parse separately
// for validation and storage rather than letting Chrono reserialize it.
fn parse_gps_time(
    value: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<chrono::DateTime<chrono::Utc>, ApiError> {
    let recorded = chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .filter(|_| value.len() <= 32 && value.ends_with('Z'))
        .map(|date| date.with_timezone(&chrono::Utc))
        .ok_or_else(|| ApiError::unprocessable("INVALID_GPS_CHECKPOINT"))?;
    if recorded < now - chrono::Duration::days(14) || recorded > now + chrono::Duration::minutes(5)
    {
        return Err(ApiError::unprocessable("INVALID_GPS_CHECKPOINT"));
    }
    Ok(recorded)
}

async fn lock_gps_lot(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    lot_id: Uuid,
) -> Result<PgRow, ApiError> {
    sqlx::query(
        "select driver_user_id,org_id,concession_geojson from public.lots where id=$1 for share",
    )
    .bind(lot_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))
}

fn check_gps_lot_access(row: &PgRow, auth: &AuthContext, actor_id: Uuid) -> Result<(), ApiError> {
    let assigned: Option<Uuid> = row.try_get("driver_user_id").map_err(ApiError::internal)?;
    let lot_org: Uuid = row.try_get("org_id").map_err(ApiError::internal)?;
    if auth.role == UserRole::Driver && assigned != Some(actor_id) {
        return Err(ApiError::forbidden("LOT_NOT_ASSIGNED"));
    }
    if auth.role == UserRole::MineOperator
        && postgres::parse_uuid(&auth.org_id, "INVALID_ORG")? != lot_org
    {
        return Err(ApiError::forbidden("LOT_NOT_OWNED"));
    }
    Ok(())
}

pub(crate) async fn list_gps_checkpoints(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[UserRole::MineOperator, UserRole::Driver],
    )?;
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let pool = require_pool(&state)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = lock_gps_lot(&mut tx, lot_id).await?;
    check_gps_lot_access(&row, &auth, actor_id)?;
    let filter_driver = (auth.role == UserRole::Driver).then_some(actor_id);
    let rows = sqlx::query(
        r#"select id,lat,lon,accuracy_m,recorded_at_utc
           from public.gps_checkpoints
           where lot_id=$1 and ($2::uuid is null or driver_user_id=$2)
           order by recorded_at_utc desc,id desc limit 501"#,
    )
    .bind(lot_id)
    .bind(filter_driver)
    .fetch_all(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let items = rows.iter().take(500).rev().map(|row| {
        Ok(json!({
            "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
            "lat":row.try_get::<f64,_>("lat").map_err(ApiError::internal)?,
            "lon":row.try_get::<f64,_>("lon").map_err(ApiError::internal)?,
            "accuracy_m":row.try_get::<f64,_>("accuracy_m").map_err(ApiError::internal)?,
            "recorded_at_utc":row.try_get::<chrono::DateTime<chrono::Utc>,_>("recorded_at_utc").map_err(ApiError::internal)?,
        }))
    }).collect::<Result<Vec<_>, ApiError>>()?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(json!({"items":items,"truncated":rows.len()>500})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct GpsRequest {
    device_id: Uuid,
    lat: f64,
    lon: f64,
    accuracy_m: f64,
    recorded_at_utc: String,
    device_sig: String,
}

pub(crate) async fn gps_checkpoint(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<GpsRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[UserRole::MineOperator, UserRole::Driver],
    )?;
    let recorded_at = parse_gps_time(&request.recorded_at_utc, chrono::Utc::now())?;
    if !(-90.0..=90.0).contains(&request.lat)
        || !(-180.0..=180.0).contains(&request.lon)
        || !request.accuracy_m.is_finite()
        || !(0.0..=100_000.0).contains(&request.accuracy_m)
    {
        return Err(ApiError::unprocessable("INVALID_GPS_CHECKPOINT"));
    }
    let pool = require_pool(&state)?;
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let payload = json!({
        "lot_id":lot_id,
        "device_id":request.device_id,
        "lat":request.lat,
        "lon":request.lon,
        "accuracy_m":request.accuracy_m,
        "recorded_at_utc":request.recorded_at_utc,
    });
    postgres::verify_device_signature(
        pool,
        &auth,
        request.device_id,
        &payload,
        &request.device_sig,
    )
    .await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = lock_gps_lot(&mut tx, lot_id).await?;
    check_gps_lot_access(&row, &auth, actor_id)?;
    let concession: Value = row
        .try_get("concession_geojson")
        .map_err(ApiError::internal)?;
    let inside_concession = point_in_geojson_polygon(request.lon, request.lat, &concession);
    let checkpoint_id = Uuid::new_v4();
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    let inserted = sqlx::query_scalar::<_, Uuid>(
        r#"insert into public.gps_checkpoints
           (id,lot_id,driver_user_id,lat,lon,accuracy_m,recorded_at_utc,inside_corridor,device_sig,payload_sha256)
           values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
           on conflict (lot_id,driver_user_id,payload_sha256)
               where payload_sha256 is not null do nothing
           returning id"#,
    )
    .bind(checkpoint_id)
    .bind(lot_id)
    .bind(actor_id)
    .bind(request.lat)
    .bind(request.lon)
    .bind(request.accuracy_m)
    .bind(recorded_at)
    .bind(inside_concession)
    .bind(&request.device_sig)
    .bind(&payload_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    if inserted.is_none() {
        let previous = sqlx::query(
            "select id, inside_corridor as inside_concession from public.gps_checkpoints where lot_id=$1 and driver_user_id=$2 and payload_sha256=$3",
        )
        .bind(lot_id)
        .bind(actor_id)
        .bind(&payload_hash)
        .fetch_one(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        let previous_id: Uuid = previous.try_get("id").map_err(ApiError::internal)?;
        let previous_inside: Option<bool> = previous
            .try_get("inside_concession")
            .map_err(ApiError::internal)?;
        tx.commit().await.map_err(ApiError::internal)?;
        return Ok((
            StatusCode::OK,
            Json(json!({"checkpoint_id":previous_id,"inside_concession":previous_inside})),
        ));
    }
    // A new in-window point may contradict a completed assessment. Invalidate
    // within the same transaction, but don't invalidate a byte-identical retry.
    super::gps::invalidate_if_late(&mut tx, lot_id, actor_id, recorded_at).await?;
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "GPS_CHECKPOINT",
        Some(lot_id),
        None,
        "ANDROID_APK",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"checkpoint_id":checkpoint_id,"inside_concession":inside_concession})),
    ))
}

#[derive(Debug, Deserialize)]
pub(crate) struct AssignDriverRequest {
    driver_user_id: Uuid,
    assign_sig: String,
}

pub(crate) async fn assign_driver(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<AssignDriverRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    let pool = require_pool(&state)?;
    let org_id = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let actor_id = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let payload = json!({"lot_id":lot_id,"driver_user_id":request.driver_user_id});
    postgres::verify_actor_signature(pool, &auth, &payload, &request.assign_sig).await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let valid_driver: bool = sqlx::query_scalar(
        r#"select exists(
             select 1 from public.users u join public.user_roles r on r.user_id=u.id
             where u.id=$1 and u.is_active and r.role='DRIVER'
           )"#,
    )
    .bind(request.driver_user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    if !valid_driver {
        return Err(ApiError::unprocessable("INVALID_DRIVER"));
    }
    let previous = sqlx::query_scalar::<_, Option<Uuid>>(
        "select driver_user_id from public.lots where id=$1 and org_id=$2 for update",
    )
    .bind(lot_id)
    .bind(org_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::forbidden("LOT_NOT_OWNED"))?;
    if let Some(previous_driver) = previous.filter(|old| *old != request.driver_user_id) {
        super::custody::assert_driver_reassignment_safe(&mut tx, lot_id, previous_driver).await?;
    }
    let updated = sqlx::query(
        "update public.lots
         set driver_user_id=$3,
             gps_route_plan_id=case when driver_user_id is distinct from $3 then null else gps_route_plan_id end
         where id=$1 and org_id=$2",
    )
        .bind(lot_id)
        .bind(org_id)
        .bind(request.driver_user_id)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    if updated.rows_affected() != 1 {
        return Err(ApiError::forbidden("LOT_NOT_OWNED"));
    }
    if previous != Some(request.driver_user_id) {
        super::gps::reset_completed(&mut tx, lot_id).await?;
        sqlx::query(
            "update public.contract_milestones
                     set assigned_user_id=$2
                     where lot_id=$1 and milestone_code='GPS_TRANSIT_VERIFIED'",
        )
        .bind(lot_id)
        .bind(request.driver_user_id)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    }
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    postgres::append_audit(
        &mut tx,
        actor_id,
        auth.role,
        "DRIVER_ASSIGNED",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(
        json!({"lot_id":lot_id,"driver_user_id":request.driver_user_id}),
    ))
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateOrganizationRequest {
    did: String,
    name: String,
    org_type: String,
    mrpam_reg_no: Option<String>,
    accreditation_id: Option<String>,
    active_pubkey_ed25519: String,
}

pub(crate) async fn create_organization(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateOrganizationRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let admin = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    if !request.did.starts_with("did:web:")
        || request.name.trim().is_empty()
        || !valid_org_type(&request.org_type)
    {
        return Err(ApiError::unprocessable("INVALID_ORGANIZATION"));
    }
    postgres::validate_public_key(&request.active_pubkey_ed25519)?;
    let pool = require_pool(&state)?;
    let org_id = Uuid::new_v4();
    let actor_id = postgres::parse_uuid(&admin.user_id, "INVALID_SUBJECT")?;
    let payload = json!({
        "org_id":org_id,
        "did":request.did,
        "name":request.name,
        "org_type":request.org_type,
        "key_version":1,
        "active_pubkey_ed25519":request.active_pubkey_ed25519,
    });
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let inserted = sqlx::query(
        r#"insert into public.organizations
           (id,did,name,org_type,mrpam_reg_no,accreditation_id,active_pubkey_ed25519,key_version)
           values ($1,$2,$3,cast($4 as public.org_type),$5,$6,$7,1)"#,
    )
    .bind(org_id)
    .bind(request.did.trim())
    .bind(request.name.trim())
    .bind(&request.org_type)
    .bind(
        request
            .mrpam_reg_no
            .as_deref()
            .filter(|value| !value.trim().is_empty()),
    )
    .bind(
        request
            .accreditation_id
            .as_deref()
            .filter(|value| !value.trim().is_empty()),
    )
    .bind(&request.active_pubkey_ed25519)
    .execute(&mut *tx)
    .await;
    if let Err(error) = inserted {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            return Err(ApiError::conflict("ORGANIZATION_EXISTS"));
        }
        return Err(ApiError::internal(error));
    }
    sqlx::query(
        r#"insert into public.org_key_history
           (org_id,key_version,pubkey_ed25519,valid_from) values ($1,1,$2,now())"#,
    )
    .bind(org_id)
    .bind(&request.active_pubkey_ed25519)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    postgres::append_audit(
        &mut tx,
        actor_id,
        admin.role,
        "ORGANIZATION_CREATED",
        None,
        None,
        "WEB_PORTAL",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(payload)))
}

pub(crate) async fn list_organizations(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let _ = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    let rows = sqlx::query(
        r#"select id,did,name,org_type::text as org_type,mrpam_reg_no,accreditation_id,
                  active_pubkey_ed25519,key_version,created_at
           from public.organizations order by created_at,id limit 1000"#,
    )
    .fetch_all(require_pool(&state)?)
    .await
    .map_err(ApiError::internal)?;
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(json!({
                "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
                "did":row.try_get::<String,_>("did").map_err(ApiError::internal)?,
                "name":row.try_get::<String,_>("name").map_err(ApiError::internal)?,
                "org_type":row.try_get::<String,_>("org_type").map_err(ApiError::internal)?,
                "mrpam_reg_no":row.try_get::<Option<String>,_>("mrpam_reg_no").map_err(ApiError::internal)?,
                "accreditation_id":row.try_get::<Option<String>,_>("accreditation_id").map_err(ApiError::internal)?,
                "active_pubkey_ed25519":row.try_get::<String,_>("active_pubkey_ed25519").map_err(ApiError::internal)?,
                "key_version":row.try_get::<i32,_>("key_version").map_err(ApiError::internal)?,
                "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
            }))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(json!({"items":items})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateUserRequest {
    org_id: Option<Uuid>,
    email: Option<String>,
    phone_e164: Option<String>,
    password: String,
    full_name: String,
    vehicle_plate: Option<String>,
    device_pubkey_ed25519: Option<String>,
    role: String,
}

pub(crate) async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let admin = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    let role =
        UserRole::parse(&request.role).ok_or_else(|| ApiError::unprocessable("INVALID_ROLE"))?;
    if request.full_name.trim().is_empty()
        || (request.email.is_none() && request.phone_e164.is_none())
        || request
            .email
            .as_deref()
            .is_some_and(|email| !email.contains('@'))
        || request
            .phone_e164
            .as_deref()
            .is_some_and(|phone| !valid_mn_phone(phone))
        || (role != UserRole::SecurityAdmin && request.org_id.is_none())
    {
        return Err(ApiError::unprocessable("INVALID_USER"));
    }
    if let Some(key) = &request.device_pubkey_ed25519 {
        postgres::validate_public_key(key)?;
    }
    auth::validate_password(&request.password)?;
    let password_phc = auth::hash_password(&state, request.password).await?;
    let pool = require_pool(&state)?;
    if let Some(org_id) = request.org_id {
        let org_type: Option<String> =
            sqlx::query_scalar("select org_type::text from public.organizations where id=$1")
                .bind(org_id)
                .fetch_optional(pool)
                .await
                .map_err(ApiError::internal)?;
        let org_type = org_type.ok_or_else(|| ApiError::unprocessable("INVALID_ORG"))?;
        if !role_matches_org(role, &org_type) {
            return Err(ApiError::unprocessable("ROLE_ORG_MISMATCH"));
        }
    }
    let user_id = Uuid::new_v4();
    let actor_id = postgres::parse_uuid(&admin.user_id, "INVALID_SUBJECT")?;
    let payload = json!({
        "user_id":user_id,
        "org_id":request.org_id,
        "email":request.email,
        "phone_e164":request.phone_e164,
        "full_name":request.full_name,
        "role":request.role,
    });
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let inserted = sqlx::query(
        r#"insert into public.users
           (id,org_id,email,phone_e164,password_phc,full_name,vehicle_plate,device_pubkey_ed25519)
           values ($1,$2,$3,$4,$5,$6,$7,$8)"#,
    )
    .bind(user_id)
    .bind(request.org_id)
    .bind(request.email.as_deref())
    .bind(request.phone_e164.as_deref())
    .bind(password_phc)
    .bind(request.full_name.trim())
    .bind(
        request
            .vehicle_plate
            .as_deref()
            .filter(|value| !value.trim().is_empty()),
    )
    .bind(request.device_pubkey_ed25519.as_deref())
    .execute(&mut *tx)
    .await;
    if let Err(error) = inserted {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            return Err(ApiError::conflict("USER_EXISTS"));
        }
        return Err(ApiError::internal(error));
    }
    sqlx::query(
        "insert into public.user_roles (user_id,role,assigned_by) values ($1,cast($2 as public.app_role),$3)",
    )
    .bind(user_id)
    .bind(&request.role)
    .bind(actor_id)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    postgres::append_audit(
        &mut tx,
        actor_id,
        admin.role,
        "USER_PROVISIONED",
        None,
        None,
        "WEB_PORTAL",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(payload)))
}

pub(crate) async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let _ = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    let rows = sqlx::query(
        r#"select u.id,u.org_id,u.email,u.phone_e164,u.full_name,u.vehicle_plate,
                  u.device_pubkey_ed25519,u.is_active,u.created_at,r.role::text as role
           from public.users u join public.user_roles r on r.user_id=u.id
           order by u.created_at,u.id limit 2000"#,
    )
    .fetch_all(require_pool(&state)?)
    .await
    .map_err(ApiError::internal)?;
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(json!({
                "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
                "org_id":row.try_get::<Option<Uuid>,_>("org_id").map_err(ApiError::internal)?,
                "email":row.try_get::<Option<String>,_>("email").map_err(ApiError::internal)?,
                "phone_e164":row.try_get::<Option<String>,_>("phone_e164").map_err(ApiError::internal)?,
                "full_name":row.try_get::<String,_>("full_name").map_err(ApiError::internal)?,
                "vehicle_plate":row.try_get::<Option<String>,_>("vehicle_plate").map_err(ApiError::internal)?,
                "device_pubkey_ed25519":row.try_get::<Option<String>,_>("device_pubkey_ed25519").map_err(ApiError::internal)?,
                "is_active":row.try_get::<bool,_>("is_active").map_err(ApiError::internal)?,
                "role":row.try_get::<String,_>("role").map_err(ApiError::internal)?,
                "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
            }))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(json!({"items":items})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RotateKeyRequest {
    new_pubkey_ed25519: String,
    new_key_version: i32,
    rotation_sig: String,
    revoke_reason: Option<String>,
}

pub(crate) async fn rotate_organization_key(
    State(state): State<AppState>,
    Path(org_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<RotateKeyRequest>,
) -> Result<Json<Value>, ApiError> {
    let admin = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    postgres::validate_public_key(&request.new_pubkey_ed25519)?;
    let pool = require_pool(&state)?;
    let actor_id = postgres::parse_uuid(&admin.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        "select active_pubkey_ed25519,key_version from public.organizations where id=$1 for update",
    )
    .bind(org_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("ORGANIZATION_NOT_FOUND"))?;
    let current_key: String = row
        .try_get("active_pubkey_ed25519")
        .map_err(ApiError::internal)?;
    let current_version: i32 = row.try_get("key_version").map_err(ApiError::internal)?;
    if request.new_key_version != current_version + 1 {
        return Err(ApiError::conflict("INVALID_KEY_VERSION"));
    }
    let payload = json!({
        "org_id":org_id,
        "from_key_version":current_version,
        "to_key_version":request.new_key_version,
        "new_pubkey_ed25519":request.new_pubkey_ed25519,
    });
    postgres::verify_with_public_key(&current_key, &payload, &request.rotation_sig)?;
    sqlx::query(
        r#"update public.org_key_history
           set revoked_at=now(),revoke_reason=$3 where org_id=$1 and key_version=$2"#,
    )
    .bind(org_id)
    .bind(current_version)
    .bind(request.revoke_reason.as_deref().unwrap_or("ROTATED"))
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    sqlx::query(
        r#"insert into public.org_key_history
           (org_id,key_version,pubkey_ed25519,valid_from) values ($1,$2,$3,now())"#,
    )
    .bind(org_id)
    .bind(request.new_key_version)
    .bind(&request.new_pubkey_ed25519)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    sqlx::query(
        "update public.organizations set active_pubkey_ed25519=$2,key_version=$3 where id=$1",
    )
    .bind(org_id)
    .bind(&request.new_pubkey_ed25519)
    .bind(request.new_key_version)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    postgres::append_audit(
        &mut tx,
        actor_id,
        admin.role,
        "KEY_ROTATED",
        None,
        None,
        "WEB_PORTAL",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(payload))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RegisterDeviceKeyRequest {
    device_id: Uuid,
    device_pubkey_ed25519: String,
    possession_sig: String,
}

pub(crate) async fn register_device_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<RegisterDeviceKeyRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let actor = authorize(&headers, &state, &ALL_ROLES)?;
    postgres::validate_public_key(&request.device_pubkey_ed25519)?;
    let actor_id = postgres::parse_uuid(&actor.user_id, "INVALID_SUBJECT")?;
    let payload = json!({
        "user_id":actor_id,
        "device_id":request.device_id,
        "device_pubkey_ed25519":request.device_pubkey_ed25519,
    });
    // Proof-of-possession prevents registering a typo or an attacker-chosen
    // public key while an access token is temporarily exposed.
    postgres::verify_with_public_key(
        &request.device_pubkey_ed25519,
        &payload,
        &request.possession_sig,
    )?;
    let pool = require_pool(&state)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let existing: Option<(String, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as(
        "select pubkey_ed25519,revoked_at from public.user_device_keys where user_id=$1 and device_id=$2 for update",
    )
    .bind(actor_id)
    .bind(request.device_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    match existing {
        Some((key, None)) if key == request.device_pubkey_ed25519 => {
            sqlx::query("update public.user_device_keys set last_seen_at=now() where user_id=$1 and device_id=$2")
                .bind(actor_id)
                .bind(request.device_id)
                .execute(&mut *tx)
                .await
                .map_err(ApiError::internal)?;
        }
        Some((_key, None)) => return Err(ApiError::conflict("DEVICE_KEY_MISMATCH")),
        Some((_key, Some(_))) => return Err(ApiError::conflict("DEVICE_KEY_REVOKED")),
        None => {
            sqlx::query(
                "insert into public.user_device_keys(user_id,device_id,pubkey_ed25519) values($1,$2,$3)",
            )
            .bind(actor_id)
            .bind(request.device_id)
            .bind(&request.device_pubkey_ed25519)
            .execute(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
        }
    }
    sqlx::query(
        "update public.users set device_pubkey_ed25519=coalesce(device_pubkey_ed25519,$2) where id=$1 and is_active",
    )
    .bind(actor_id)
    .bind(&request.device_pubkey_ed25519)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let payload_hash = sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?);
    postgres::append_audit(
        &mut tx,
        actor_id,
        actor.role,
        "DEVICE_KEY_REGISTERED",
        None,
        None,
        "ANDROID_APK",
        &payload_hash,
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"device_id":request.device_id,"registered":true})),
    ))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ProvisionNtagRequest {
    uid_hex: String,
    sdm_file_read_key_hex: String,
}

pub(crate) async fn provision_ntag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ProvisionNtagRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let admin = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    let uid = request.uid_hex.trim().to_ascii_uppercase();
    if !is_hex_len(&uid, 14) {
        return Err(ApiError::unprocessable("INVALID_NTAG_UID"));
    }
    let file_key: [u8; 16] = hex::decode(request.sdm_file_read_key_hex.trim())
        .map_err(|_| ApiError::unprocessable("INVALID_NTAG_KEY"))?
        .try_into()
        .map_err(|_| ApiError::unprocessable("INVALID_NTAG_KEY"))?;
    let kek = state
        .config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let profile = "PLAIN_UID_COUNTER_EMPTY_INPUT";
    let envelope = encrypt_aes256_gcm(&file_key, kek, &json!({"uid":uid,"profile":profile}))
        .map_err(ApiError::internal)?;
    let actor_id = postgres::parse_uuid(&admin.user_id, "INVALID_SUBJECT")?;
    let pool = require_pool(&state)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    sqlx::query(
        r#"insert into public.ntag_sdm_keys
           (uid_hex,key_ciphertext,key_nonce_12b,profile,provisioned_by)
           values($1,$2,$3,$4,$5)
           on conflict(uid_hex) do update set
             key_ciphertext=excluded.key_ciphertext,key_nonce_12b=excluded.key_nonce_12b,
             profile=excluded.profile,last_read_ctr=-1,active=true,
             provisioned_by=excluded.provisioned_by,provisioned_at=now()"#,
    )
    .bind(&uid)
    .bind(envelope.ciphertext)
    .bind(envelope.nonce.to_vec())
    .bind(profile)
    .bind(actor_id)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let payload = json!({"uid":uid,"profile":profile});
    postgres::append_audit(
        &mut tx,
        actor_id,
        admin.role,
        "NTAG_SDM_KEY_PROVISIONED",
        None,
        None,
        "WEB_PORTAL",
        &sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?),
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(payload)))
}

pub(crate) async fn list_sync_conflicts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    let pool = require_pool(&state)?;
    let rows = sqlx::query(
        r#"select id,lot_id,device_id,expected_parent_hash::text,server_head_hash::text,
                  rejected_payload,resolved_at,resolved_by,resolution_code,resolution_note
           from public.sync_conflicts order by resolved_at nulls first,id"#,
    )
    .fetch_all(pool)
    .await
    .map_err(ApiError::internal)?;
    let items = rows
        .into_iter()
        .map(|row| {
            Ok(json!({
                "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
                "lot_id":row.try_get::<Uuid,_>("lot_id").map_err(ApiError::internal)?,
                "device_id":row.try_get::<Uuid,_>("device_id").map_err(ApiError::internal)?,
                "expected_parent_hash":row.try_get::<String,_>("expected_parent_hash").map_err(ApiError::internal)?,
                "server_head_hash":row.try_get::<String,_>("server_head_hash").map_err(ApiError::internal)?,
                "rejected_payload":row.try_get::<Value,_>("rejected_payload").map_err(ApiError::internal)?,
                "resolved_at":row.try_get::<Option<chrono::DateTime<chrono::Utc>>,_>("resolved_at").map_err(ApiError::internal)?,
                "resolved_by":row.try_get::<Option<Uuid>,_>("resolved_by").map_err(ApiError::internal)?,
                "resolution_code":row.try_get::<Option<String>,_>("resolution_code").map_err(ApiError::internal)?,
                "resolution_note":row.try_get::<Option<String>,_>("resolution_note").map_err(ApiError::internal)?,
            }))
        })
        .collect::<Result<Vec<Value>, ApiError>>()?;
    Ok(Json(json!({"items":items})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ResolveSyncConflictRequest {
    resolution_code: String,
    resolution_note: Option<String>,
}

pub(crate) async fn resolve_sync_conflict(
    State(state): State<AppState>,
    Path(conflict_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ResolveSyncConflictRequest>,
) -> Result<Json<Value>, ApiError> {
    let admin = authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    if !matches!(
        request.resolution_code.as_str(),
        "SUPERSEDED_LOCAL" | "RETRY_AS_NEW_REVISION" | "INVALID_MUTATION"
    ) {
        return Err(ApiError::unprocessable("INVALID_CONFLICT_RESOLUTION"));
    }
    if request
        .resolution_note
        .as_ref()
        .is_some_and(|note| note.chars().count() > 500)
    {
        return Err(ApiError::unprocessable("RESOLUTION_NOTE_TOO_LONG"));
    }
    let pool = require_pool(&state)?;
    let actor_id = postgres::parse_uuid(&admin.user_id, "INVALID_SUBJECT")?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let lot_id: Uuid = sqlx::query_scalar(
        r#"update public.sync_conflicts
           set resolved_at=now(),resolved_by=$2,resolution_code=$3,resolution_note=$4
           where id=$1 and resolved_at is null returning lot_id"#,
    )
    .bind(conflict_id)
    .bind(actor_id)
    .bind(&request.resolution_code)
    .bind(&request.resolution_note)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::conflict("CONFLICT_ALREADY_RESOLVED_OR_MISSING"))?;
    let payload = json!({
        "conflict_id":conflict_id,
        "lot_id":lot_id,
        "resolution_code":request.resolution_code,
        "resolution_note":request.resolution_note,
    });
    postgres::append_audit(
        &mut tx,
        actor_id,
        admin.role,
        "SYNC_CONFLICT_RESOLVED",
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &sha256_hex(&canonicalize(&payload).map_err(ApiError::internal)?),
        true,
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(payload))
}

fn valid_org_type(value: &str) -> bool {
    matches!(
        value,
        "MINE" | "TRANSPORT" | "ENERGY" | "LAB" | "BUYER_CUSTOMS" | "REGULATOR"
    )
}

fn is_hex_len(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_mn_phone(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 12
        && value.starts_with("+976")
        && matches!(bytes[4], b'6' | b'8' | b'9')
        && bytes[5..].iter().all(u8::is_ascii_digit)
}

fn role_matches_org(role: UserRole, org_type: &str) -> bool {
    matches!(
        (role, org_type),
        (UserRole::MineOperator, "MINE")
            | (UserRole::Driver, "TRANSPORT" | "MINE")
            | (UserRole::EnergyProvider, "ENERGY")
            | (UserRole::LabAuditor, "LAB")
            | (UserRole::CustomsBuyer, "BUYER_CUSTOMS" | "REGULATOR")
            | (UserRole::SecurityAdmin, _)
    )
}

fn validate_pdf(bytes: &[u8]) -> Result<(), ApiError> {
    if bytes.len() > MAX_PDF_BYTES {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PDF_TOO_LARGE",
            Value::Null,
        ));
    }
    if !bytes.starts_with(b"%PDF-") || !bytes.windows(5).any(|window| window == b"%%EOF") {
        return Err(ApiError::unprocessable("INVALID_PDF"));
    }
    if bytes.windows(8).any(|window| window == b"/Encrypt") {
        return Err(ApiError::unprocessable("ENCRYPTED_PDF_NOT_ALLOWED"));
    }
    let eof = bytes
        .windows(5)
        .rposition(|window| window == b"%%EOF")
        .ok_or_else(|| ApiError::unprocessable("INVALID_PDF_EOF"))?;
    if bytes[eof + 5..]
        .iter()
        .any(|byte| !matches!(byte, 0 | b' ' | b'\t' | b'\n' | b'\r' | 0x0c))
    {
        return Err(ApiError::unprocessable("SHADOW_ATTACK_DETECTED"));
    }
    Ok(())
}

fn validate_milestone(milestone: &MilestoneRequest) -> Result<(), ApiError> {
    let expected_role = match milestone.milestone_code.as_str() {
        "LOT_SEALED" => "MINE_OPERATOR",
        "GPS_TRANSIT_VERIFIED" => "DRIVER",
        "IREC_ATTACHED" => "ENERGY_PROVIDER",
        "ASSAY_SIGNED" => "LAB_AUDITOR",
        "EXPORT_GATE_CLEARED" => "CUSTOMS_BUYER",
        _ => return Err(ApiError::unprocessable("INVALID_MILESTONE")),
    };
    if milestone.assigned_role != expected_role {
        return Err(ApiError::unprocessable("INVALID_MILESTONE"));
    }
    Ok(())
}

fn milestone_json(row: PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "id":row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
        "assigned_role":row.try_get::<String,_>("assigned_role").map_err(ApiError::internal)?,
        "assigned_user_id":row.try_get::<Option<Uuid>,_>("assigned_user_id").map_err(ApiError::internal)?,
        "milestone_code":row.try_get::<String,_>("milestone_code").map_err(ApiError::internal)?,
        "due_at_utc":row.try_get::<Option<chrono::DateTime<chrono::Utc>>,_>("due_at_utc").map_err(ApiError::internal)?,
        "completed_at_utc":row.try_get::<Option<chrono::DateTime<chrono::Utc>>,_>("completed_at_utc").map_err(ApiError::internal)?,
        "status":row.try_get::<String,_>("status").map_err(ApiError::internal)?,
    }))
}

fn revision_export_json(row: PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "rev_num":row.try_get::<i32,_>("rev_num").map_err(ApiError::internal)?,
        "prev_jcs_hash":row.try_get::<String,_>("prev_jcs_hash").map_err(ApiError::internal)?,
        "jcs_sha256":row.try_get::<String,_>("jcs_sha256").map_err(ApiError::internal)?,
        "net_weight_t":row.try_get::<String,_>("net_weight_t").map_err(ApiError::internal)?,
        "cu_grade_pct":row.try_get::<Option<String>,_>("cu_grade_pct").map_err(ApiError::internal)?,
        "moisture_pct":row.try_get::<Option<String>,_>("moisture_pct").map_err(ApiError::internal)?,
        "irec_cert_id":row.try_get::<Option<String>,_>("irec_cert_id").map_err(ApiError::internal)?,
        "scope2_tco2_per_t":row.try_get::<Option<String>,_>("scope2_tco2_per_t").map_err(ApiError::internal)?,
        "lab_pdf_sha256":row.try_get::<Option<String>,_>("lab_pdf_sha256").map_err(ApiError::internal)?,
        "mine_sig":row.try_get::<String,_>("mine_sig").map_err(ApiError::internal)?,
        "energy_sig":row.try_get::<Option<String>,_>("energy_sig").map_err(ApiError::internal)?,
        "lab_sig":row.try_get::<Option<String>,_>("lab_sig").map_err(ApiError::internal)?,
        "anchor_tx_hash":row.try_get::<Option<String>,_>("anchor_tx_hash").map_err(ApiError::internal)?,
        "anchor_block":row.try_get::<Option<i64>,_>("anchor_block").map_err(ApiError::internal)?,
        "state":row.try_get::<String,_>("state").map_err(ApiError::internal)?,
        "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
    }))
}

fn audit_export_json(row: PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "chain_id":row.try_get::<String,_>("chain_id").map_err(ApiError::internal)?,
        "seq":row.try_get::<i64,_>("seq").map_err(ApiError::internal)?,
        "created_at":row.try_get::<chrono::DateTime<chrono::Utc>,_>("created_at").map_err(ApiError::internal)?,
        "actor_id":row.try_get::<Option<Uuid>,_>("actor_id").map_err(ApiError::internal)?,
        "role":row.try_get::<String,_>("role").map_err(ApiError::internal)?,
        "event_type":row.try_get::<String,_>("event_type").map_err(ApiError::internal)?,
        "rev_num":row.try_get::<Option<i32>,_>("rev_num").map_err(ApiError::internal)?,
        "source_client":row.try_get::<String,_>("source_client").map_err(ApiError::internal)?,
        "prev_hash":row.try_get::<String,_>("prev_hash").map_err(ApiError::internal)?,
        "curr_hash":row.try_get::<String,_>("curr_hash").map_err(ApiError::internal)?,
        "payload_jcs_sha256":row.try_get::<String,_>("payload_jcs_sha256").map_err(ApiError::internal)?,
        "sig_valid":row.try_get::<bool,_>("sig_valid").map_err(ApiError::internal)?,
    }))
}

fn positive_decimal(value: &str, code: &'static str) -> Result<(), ApiError> {
    if super::is_canonical_decimal(value, false) {
        Ok(())
    } else {
        Err(ApiError::unprocessable(code))
    }
}

fn nonnegative_decimal(value: &str, code: &'static str) -> Result<(), ApiError> {
    if super::is_canonical_decimal(value, true) {
        Ok(())
    } else {
        Err(ApiError::unprocessable(code))
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn point_in_geojson_polygon(lon: f64, lat: f64, geojson: &Value) -> bool {
    let Some(ring) = geojson
        .get("coordinates")
        .and_then(Value::as_array)
        .and_then(|rings| rings.first())
        .and_then(Value::as_array)
    else {
        return false;
    };
    let points: Vec<(f64, f64)> = ring
        .iter()
        .filter_map(|point| {
            let values = point.as_array()?;
            Some((values.first()?.as_f64()?, values.get(1)?.as_f64()?))
        })
        .collect();
    if points.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut previous = points.len() - 1;
    for current in 0..points.len() {
        let (x1, y1) = points[current];
        let (x2, y2) = points[previous];
        if ((y1 > lat) != (y2 > lat)) && (lon < (x2 - x1) * (lat - y1) / (y2 - y1) + x1) {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

fn role_name(role: UserRole) -> &'static str {
    match role {
        UserRole::MineOperator => "MINE_OPERATOR",
        UserRole::Driver => "DRIVER",
        UserRole::EnergyProvider => "ENERGY_PROVIDER",
        UserRole::LabAuditor => "LAB_AUDITOR",
        UserRole::CustomsBuyer => "CUSTOMS_BUYER",
        UserRole::SecurityAdmin => "SECURITY_ADMIN",
    }
}

fn require_pool(state: &AppState) -> Result<&sqlx::PgPool, ApiError> {
    state.pool.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DATABASE_REQUIRED",
            Value::Null,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygon_check_handles_inside_and_outside_points() {
        let polygon = json!({
            "type":"Polygon",
            "coordinates":[[[104.0,43.0],[105.0,43.0],[105.0,44.0],[104.0,44.0],[104.0,43.0]]]
        });
        assert!(point_in_geojson_polygon(104.5, 43.5, &polygon));
        assert!(!point_in_geojson_polygon(106.0, 43.5, &polygon));
    }

    #[test]
    fn pdf_shadow_suffix_is_rejected() {
        assert!(validate_pdf(b"%PDF-1.7\n%%EOF\n").is_ok());
        assert!(validate_pdf(b"%PDF-1.7\n%%EOF\n<script>").is_err());
    }
}
