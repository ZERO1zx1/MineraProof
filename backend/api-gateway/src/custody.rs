use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use mineraproof_trust_core::{canonicalize, sha256_hex};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{ApiError, AppState, UserRole, authorize, postgres};

const REGISTERED: &str = "SAMPLE_REGISTERED";
const OFFERED: &str = "SAMPLE_TRANSFER_OFFERED";
const ACCEPTED: &str = "SAMPLE_TRANSFER_ACCEPTED";
const CANCELLED: &str = "SAMPLE_TRANSFER_CANCELLED";
const READ_ROLES: [UserRole; 4] = [
    UserRole::MineOperator,
    UserRole::Driver,
    UserRole::LabAuditor,
    UserRole::SecurityAdmin,
];
const WRITE_ROLES: [UserRole; 3] = [
    UserRole::MineOperator,
    UserRole::Driver,
    UserRole::LabAuditor,
];

type Tx<'a> = Transaction<'a, Postgres>;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/lots/{lot_id}/samples", get(list).post(register))
        .route("/api/v1/lots/{lot_id}/samples/{sample_code}", get(history))
        .route(
            "/api/v1/lots/{lot_id}/samples/{sample_code}/offer",
            post(offer),
        )
        .route(
            "/api/v1/lots/{lot_id}/samples/{sample_code}/accept",
            post(accept),
        )
        .route(
            "/api/v1/lots/{lot_id}/samples/{sample_code}/cancel",
            post(cancel),
        )
}

#[derive(FromRow)]
struct Lot {
    org_id: Uuid,
    driver_user_id: Option<Uuid>,
    status: String,
}

#[derive(FromRow)]
struct Sample {
    sample_code: String,
    seal_code: String,
    holder_user_id: Uuid,
    last_seq: i32,
    pending_offer_id: Option<Uuid>,
    pending_to_user_id: Option<Uuid>,
}

impl Sample {
    fn view(&self) -> Value {
        let pending = self
            .pending_offer_id
            .zip(self.pending_to_user_id)
            .map(|(offer_id, to_user_id)| json!({"offer_id":offer_id,"to_user_id":to_user_id}));
        json!({
            "sample_code":self.sample_code,"seal_code":self.seal_code,
            "holder_user_id":self.holder_user_id,"pending":pending,
        })
    }
}

const SAMPLE_COLUMNS: &str =
    "sample_code,seal_code,holder_user_id,last_seq,pending_offer_id,pending_to_user_id";

#[derive(FromRow)]
struct Event {
    seq: i32,
    event: String,
    actor_user_id: Uuid,
    to_user_id: Option<Uuid>,
    offer_id: Option<Uuid>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterRequest {
    sample_code: String,
    seal_code: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferRequest {
    to_user_id: Uuid,
    offer_id: Uuid,
    signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResolveRequest {
    offer_id: Uuid,
    signature: String,
}

fn pool(state: &AppState) -> Result<&PgPool, ApiError> {
    state.pool.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "DATABASE_REQUIRED",
            Value::Null,
        )
    })
}

fn validate_code(code: &str) -> Result<(), ApiError> {
    let alnum = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
    if code.len() > 80
        || !code.bytes().next().is_some_and(alnum)
        || !code
            .bytes()
            .all(|byte| alnum(byte) || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(ApiError::unprocessable("INVALID_CUSTODY_CODE"));
    }
    Ok(())
}

async fn load_lot(tx: &mut Tx<'_>, lot_id: Uuid, write: bool) -> Result<Lot, ApiError> {
    let lock = if write { "for update" } else { "for share" };
    let query =
        format!("select org_id,driver_user_id,status::text from public.lots where id=$1 {lock}");
    let lot = sqlx::query_as::<_, Lot>(&query)
        .bind(lot_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    if write && matches!(lot.status.as_str(), "VOIDED" | "DISPUTED") {
        return Err(ApiError::conflict("LOT_NOT_OPEN_FOR_CUSTODY"));
    }
    Ok(lot)
}

async fn active_lab(tx: &mut Tx<'_>, lot_id: Uuid) -> Result<Option<Uuid>, ApiError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"select m.assigned_user_id from public.contract_milestones m
           join public.lot_contracts c on c.id=m.contract_id and c.lot_id=m.lot_id
           where m.lot_id=$1 and m.milestone_code='ASSAY_SIGNED'
             and m.assigned_role='LAB_AUDITOR' and m.assigned_user_id is not null
             and c.status='ACTIVE'
           for share of m,c"#,
    )
    .bind(lot_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)
}

async fn actor_key(
    tx: &mut Tx<'_>,
    actor: Uuid,
    org: Uuid,
    role: UserRole,
) -> Result<Option<String>, ApiError> {
    sqlx::query_scalar::<_, Option<String>>(
        r#"select u.device_pubkey_ed25519 from public.users u
           join public.user_roles r on r.user_id=u.id
           where u.id=$1 and u.org_id=$2 and u.is_active and r.role::text=$3
           for share of u,r"#,
    )
    .bind(actor)
    .bind(org)
    .bind(role.as_str())
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::forbidden("CUSTODY_ACTIVE_ROLE_REQUIRED"))
}

async fn active_recipient(tx: &mut Tx<'_>, user: Uuid, role: UserRole) -> Result<(), ApiError> {
    let active = sqlx::query_scalar::<_, Uuid>(
        r#"select u.id from public.users u join public.user_roles r on r.user_id=u.id
           where u.id=$1 and u.is_active and r.role::text=$2 for share of u,r"#,
    )
    .bind(user)
    .bind(role.as_str())
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    if active.is_none() {
        return Err(ApiError::forbidden("CUSTODY_RECIPIENT_NOT_ASSIGNED"));
    }
    Ok(())
}

fn verify_signature(
    key: Option<String>,
    value: &Value,
    signature: &str,
) -> Result<String, ApiError> {
    let key = key.ok_or_else(|| ApiError::forbidden("CUSTODY_PERSONAL_SIGNING_KEY_REQUIRED"))?;
    postgres::verify_with_public_key(&key, value, signature)?;
    Ok(key)
}

fn permit(
    role: UserRole,
    actor: Uuid,
    org: Uuid,
    lot: &Lot,
    lab: Option<Uuid>,
) -> Result<(), ApiError> {
    let allowed = match role {
        UserRole::MineOperator => lot.org_id == org,
        UserRole::Driver => lot.driver_user_id == Some(actor),
        UserRole::LabAuditor => lab == Some(actor),
        UserRole::SecurityAdmin => true,
        _ => false,
    };
    if !allowed {
        return Err(ApiError::forbidden("CUSTODY_LOT_NOT_ASSIGNED"));
    }
    Ok(())
}

async fn sample(tx: &mut Tx<'_>, lot_id: Uuid, code: &str) -> Result<Sample, ApiError> {
    sqlx::query_as::<_, Sample>(&format!(
        "select {SAMPLE_COLUMNS} from public.lot_sample_custody where lot_id=$1 and sample_code=$2",
    ))
    .bind(lot_id)
    .bind(code)
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::not_found("SAMPLE_NOT_FOUND"))
}

struct SignedEvent<'a> {
    event: &'static str,
    signature: &'a str,
    payload: &'a Value,
    key: &'a str,
    seq: i32,
    actor: Uuid,
    role: UserRole,
    to: Option<Uuid>,
    offer_id: Option<Uuid>,
}

async fn append_event(
    tx: &mut Tx<'_>,
    lot_id: Uuid,
    code: &str,
    signed: SignedEvent<'_>,
) -> Result<(), ApiError> {
    let hash = sha256_hex(&canonicalize(signed.payload).map_err(ApiError::internal)?);
    let added = sqlx::query(
        r#"insert into public.sample_custody_events
              (lot_id,sample_code,seq,event,actor_user_id,to_user_id,offer_id,actor_pubkey_ed25519,signature,payload_sha256)
           values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
           on conflict do nothing"#,
    ).bind(lot_id).bind(code).bind(signed.seq).bind(signed.event).bind(signed.actor)
    .bind(signed.to).bind(signed.offer_id).bind(signed.key).bind(signed.signature)
    .bind(&hash).execute(&mut **tx).await.map_err(ApiError::internal)?;
    if added.rows_affected() != 1 {
        return Err(ApiError::conflict("CUSTODY_EVENT_ALREADY_RECORDED"));
    }
    postgres::append_audit(
        tx,
        signed.actor,
        signed.role,
        signed.event,
        Some(lot_id),
        None,
        "WEB_PORTAL",
        &hash,
        true,
    )
    .await
}

// Call under the existing lot lock before signing consumes a draft.
pub(crate) async fn assert_received_for_assay(
    tx: &mut Tx<'_>,
    lot_id: Uuid,
    code: &str,
    lab: Uuid,
) -> Result<i32, ApiError> {
    let accepted = sqlx::query_scalar::<_, i32>(
        r#"select holder_seq from public.lot_sample_custody
           where lot_id=$1 and sample_code=$2 and holder_user_id=$3
             and holder_event='SAMPLE_TRANSFER_ACCEPTED' and pending_offer_id is null"#,
    )
    .bind(lot_id)
    .bind(code)
    .bind(lab)
    .fetch_optional(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    accepted.ok_or_else(|| ApiError::conflict("SAMPLE_CUSTODY_NOT_ACCEPTED_BY_LAB"))
}

// Lot is already locked by assign_driver, the same lock serializing handoffs.
pub(crate) async fn assert_driver_reassignment_safe(
    tx: &mut Tx<'_>,
    lot_id: Uuid,
    driver: Uuid,
) -> Result<(), ApiError> {
    let (holds_sample, pending_offers) = sqlx::query_as::<_, (bool, bool)>(
        r#"select coalesce(bool_or(holder_user_id=$2),false),
                  coalesce(bool_or(pending_to_user_id=$2),false)
           from public.lot_sample_custody where lot_id=$1"#,
    )
    .bind(lot_id)
    .bind(driver)
    .fetch_one(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    if holds_sample {
        return Err(ApiError::conflict("DRIVER_HOLDS_CUSTODY_SAMPLE"));
    }
    if pending_offers {
        return Err(ApiError::conflict("DRIVER_HAS_OPEN_CUSTODY_OFFER"));
    }
    Ok(())
}

async fn list(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &READ_ROLES)?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let lot = load_lot(&mut tx, lot_id, false).await?;
    let lab = active_lab(&mut tx, lot_id).await?;
    permit(auth.role, actor, org, &lot, lab)?;
    actor_key(&mut tx, actor, org, auth.role).await?;
    let rows = sqlx::query_as::<_, Sample>(&format!(
        "select {SAMPLE_COLUMNS} from public.lot_sample_custody where lot_id=$1 order by sample_code limit 101"
    )).bind(lot_id).fetch_all(&mut *tx).await.map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(
        json!({"items":rows.iter().take(100).map(Sample::view).collect::<Vec<_>>(),"truncated":rows.len()>100,
        "candidates":{"driver_user_id":lot.driver_user_id,"lab_user_id":lab}}),
    ))
}

async fn history(
    State(state): State<AppState>,
    Path((lot_id, code)): Path<(Uuid, String)>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &READ_ROLES)?;
    validate_code(&code)?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let lot = load_lot(&mut tx, lot_id, false).await?;
    let lab = active_lab(&mut tx, lot_id).await?;
    permit(auth.role, actor, org, &lot, lab)?;
    actor_key(&mut tx, actor, org, auth.role).await?;
    let mut view = sample(&mut tx, lot_id, &code).await?.view();
    let rows = sqlx::query_as::<_, Event>(
        r#"select seq,event,actor_user_id,to_user_id,offer_id,created_at
           from public.sample_custody_events where lot_id=$1 and sample_code=$2 order by seq desc limit 101"#,
    ).bind(lot_id).bind(&code).fetch_all(&mut *tx).await.map_err(ApiError::internal)?;
    view["events"] = json!(rows.iter().take(100).rev().map(|event| json!({
        "seq":event.seq,"event":event.event,"actor_user_id":event.actor_user_id,
        "to_user_id":event.to_user_id,"offer_id":event.offer_id,"created_at":event.created_at,
    })).collect::<Vec<_>>());
    view["truncated"] = json!(rows.len() > 100);
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(view))
}

async fn register(
    State(state): State<AppState>,
    Path(lot_id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    validate_code(&body.sample_code)?;
    validate_code(&body.seal_code)?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let lot = load_lot(&mut tx, lot_id, true).await?;
    permit(auth.role, actor, org, &lot, None)?;
    let payload = json!({"event":REGISTERED,"lot_id":lot_id,"sample_code":body.sample_code,"seal_code":body.seal_code});
    let key = verify_signature(
        actor_key(&mut tx, actor, org, auth.role).await?,
        &payload,
        &body.signature,
    )?;
    let inserted = sqlx::query(
        "insert into public.lot_samples(lot_id,sample_code,seal_code) values ($1,$2,$3) on conflict do nothing"
    ).bind(lot_id).bind(&body.sample_code).bind(&body.seal_code)
    .execute(&mut *tx).await.map_err(ApiError::internal)?;
    if inserted.rows_affected() != 1 {
        return Err(ApiError::conflict("SAMPLE_OR_SEAL_ALREADY_REGISTERED"));
    }
    append_event(
        &mut tx,
        lot_id,
        &body.sample_code,
        SignedEvent {
            event: REGISTERED,
            signature: &body.signature,
            payload: &payload,
            key: &key,
            seq: 1,
            actor,
            role: auth.role,
            to: None,
            offer_id: None,
        },
    )
    .await?;
    let view = sample(&mut tx, lot_id, &body.sample_code).await?.view();
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn offer(
    State(state): State<AppState>,
    Path((lot_id, code)): Path<(Uuid, String)>,
    headers: HeaderMap,
    Json(body): Json<OfferRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[UserRole::MineOperator, UserRole::Driver],
    )?;
    validate_code(&code)?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    if actor == body.to_user_id || body.offer_id.is_nil() {
        return Err(ApiError::unprocessable("INVALID_CUSTODY_OFFER"));
    }
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let lot = load_lot(&mut tx, lot_id, true).await?;
    let lab = active_lab(&mut tx, lot_id).await?;
    permit(auth.role, actor, org, &lot, lab)?;
    let current = sample(&mut tx, lot_id, &code).await?;
    if current.holder_user_id != actor || current.pending_offer_id.is_some() {
        return Err(ApiError::conflict("CUSTODY_NOT_AVAILABLE_FOR_OFFER"));
    }
    let to_role = if lab == Some(body.to_user_id) {
        UserRole::LabAuditor
    } else if auth.role == UserRole::MineOperator && lot.driver_user_id == Some(body.to_user_id) {
        UserRole::Driver
    } else {
        return Err(ApiError::forbidden("CUSTODY_RECIPIENT_NOT_ASSIGNED"));
    };
    active_recipient(&mut tx, body.to_user_id, to_role).await?;
    let payload = json!({"event":OFFERED,"lot_id":lot_id,"sample_code":code,"to_user_id":body.to_user_id,"offer_id":body.offer_id});
    let key = verify_signature(
        actor_key(&mut tx, actor, org, auth.role).await?,
        &payload,
        &body.signature,
    )?;
    append_event(
        &mut tx,
        lot_id,
        &code,
        SignedEvent {
            event: OFFERED,
            signature: &body.signature,
            payload: &payload,
            key: &key,
            seq: next_seq(&current)?,
            actor,
            role: auth.role,
            to: Some(body.to_user_id),
            offer_id: Some(body.offer_id),
        },
    )
    .await?;
    let view = sample(&mut tx, lot_id, &code).await?.view();
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(view)))
}

fn next_seq(current: &Sample) -> Result<i32, ApiError> {
    current
        .last_seq
        .checked_add(1)
        .ok_or_else(|| ApiError::conflict("CUSTODY_SEQUENCE_FULL"))
}

async fn accept(
    State(state): State<AppState>,
    Path((lot_id, code)): Path<(Uuid, String)>,
    headers: HeaderMap,
    Json(body): Json<ResolveRequest>,
) -> Result<Json<Value>, ApiError> {
    resolve(state, lot_id, code, headers, body, ACCEPTED).await
}

async fn cancel(
    State(state): State<AppState>,
    Path((lot_id, code)): Path<(Uuid, String)>,
    headers: HeaderMap,
    Json(body): Json<ResolveRequest>,
) -> Result<Json<Value>, ApiError> {
    resolve(state, lot_id, code, headers, body, CANCELLED).await
}

async fn resolve(
    state: AppState,
    lot_id: Uuid,
    code: String,
    headers: HeaderMap,
    body: ResolveRequest,
    event: &'static str,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &WRITE_ROLES)?;
    validate_code(&code)?;
    let actor = postgres::parse_uuid(&auth.user_id, "INVALID_SUBJECT")?;
    let org = postgres::parse_uuid(&auth.org_id, "INVALID_ORG")?;
    let mut tx = pool(&state)?.begin().await.map_err(ApiError::internal)?;
    let lot = load_lot(&mut tx, lot_id, true).await?;
    let lab = active_lab(&mut tx, lot_id).await?;
    permit(auth.role, actor, org, &lot, lab)?;
    let current = sample(&mut tx, lot_id, &code).await?;
    let target = current
        .pending_to_user_id
        .filter(|_| current.pending_offer_id == Some(body.offer_id))
        .ok_or_else(|| ApiError::conflict("CUSTODY_OFFER_NOT_PENDING"))?;
    let allowed = if event == ACCEPTED {
        actor == target && matches!(auth.role, UserRole::Driver | UserRole::LabAuditor)
    } else {
        actor == current.holder_user_id
            && matches!(auth.role, UserRole::MineOperator | UserRole::Driver)
    };
    if !allowed {
        return Err(ApiError::forbidden("CUSTODY_OFFER_NOT_YOURS"));
    }
    let payload =
        json!({"event":event,"lot_id":lot_id,"sample_code":code,"offer_id":body.offer_id});
    let key = verify_signature(
        actor_key(&mut tx, actor, org, auth.role).await?,
        &payload,
        &body.signature,
    )?;
    append_event(
        &mut tx,
        lot_id,
        &code,
        SignedEvent {
            event,
            signature: &body.signature,
            payload: &payload,
            key: &key,
            seq: next_seq(&current)?,
            actor,
            role: auth.role,
            to: Some(target),
            offer_id: Some(body.offer_id),
        },
    )
    .await?;
    let view = sample(&mut tx, lot_id, &code).await?.view();
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(view))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custody_codes_are_canonical_and_safe_in_url_paths() {
        for valid in ["SYN-A.1_2", "01", "A"] {
            assert!(validate_code(valid).is_ok());
        }
        for invalid in ["", "s1", "A/1", ".A", "01 ", "А"] {
            assert!(validate_code(invalid).is_err());
        }
        assert!(validate_code(&"A".repeat(81)).is_err());
    }
}
