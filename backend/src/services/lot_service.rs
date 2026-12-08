use crate::crypto::ed25519::{
    canonical_value, ensure_hex_64, sha256_hex, verify_canonical_signature_b64, GENESIS_HASH,
};
use crate::error::AppError;
use crate::extensions::anchor_hook::AnchorReceipt;
use crate::middleware::auth_jwt::AuthUser;
use crate::middleware::rbac::Role;
use crate::services::audit_chain::{append_in_tx, AuditEvent};
use crate::state::AppState;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

pub const CLOCK_SKEW_LIMIT_SECS: i64 = 300;

/// Canonical signed revision payload shared by the online API and the offline
/// sync outbox. `data` is the domain-specific snapshot (assay, weights, ...).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevisionPayload {
    #[serde(alias = "lotCode")]
    pub lot_code: String,
    #[serde(alias = "revNo")]
    pub rev_no: i32,
    #[serde(default, alias = "parentHash")]
    pub parent_hash: Option<String>,
    #[serde(alias = "pdfSha256")]
    pub pdf_sha256: String,
    #[serde(default, alias = "pdfBytes")]
    pub pdf_bytes: i64,
    #[serde(default = "default_true", alias = "eofClean")]
    pub eof_clean: bool,
    #[serde(default, alias = "recordedAt")]
    pub recorded_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, alias = "netWmt")]
    pub net_wmt: Option<String>,
    #[serde(default, alias = "truckPlate")]
    pub truck_plate: Option<String>,
    #[serde(default)]
    pub data: Value,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionOutcome {
    pub lot_code: String,
    pub lot_id: Uuid,
    pub rev_no: i32,
    pub effective_revision: i32,
    pub rev_hash: String,
    pub status: String,
    pub idempotent: bool,
    pub pdf_sha256: String,
    pub eof_clean: bool,
    pub recorded_at: DateTime<Utc>,
    pub clock_skew_seconds: i64,
    pub clock_skew_flagged: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<AnchorReceipt>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LotSummary {
    pub id: Uuid,
    pub lot_code: String,
    pub effective_revision: i32,
    pub status: String,
    pub curr_hash: String,
    pub net_wmt: Option<String>,
    pub truck_plate: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub pdf_sha256: Option<String>,
    pub recorded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LotList {
    pub items: Vec<LotSummary>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RevisionView {
    pub rev_no: i32,
    pub rev_hash: String,
    pub pdf_sha256: String,
    pub pdf_bytes: i64,
    pub eof_clean: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExportDecision {
    Approve,
    Hold,
    Block,
}

impl ExportDecision {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_uppercase().as_str() {
            "APPROVE" => Some(ExportDecision::Approve),
            "HOLD" => Some(ExportDecision::Hold),
            "BLOCK" => Some(ExportDecision::Block),
            _ => None,
        }
    }

    pub fn target_status(self) -> &'static str {
        match self {
            ExportDecision::Approve => "APPROVED",
            ExportDecision::Hold => "HOLD",
            ExportDecision::Block => "BLOCKED",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOutcome {
    pub lot_code: String,
    pub decision: ExportDecision,
    pub previous_status: String,
    pub status: String,
    pub effective_revision: i32,
    pub curr_hash: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfVerifyResult {
    pub status: String,
    #[serde(rename = "pdfSha256")]
    pub sha256: String,
    pub lot_code: Option<String>,
    pub rev_no: Option<i32>,
    pub effective_revision: Option<i32>,
    pub checked_at: DateTime<Utc>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictView {
    pub id: Uuid,
    pub lot_code: String,
    pub status: String,
    pub resolution: Option<String>,
    pub resolution_note: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoidOutcome {
    pub lot_code: String,
    pub previous_status: String,
    pub status: String,
    pub reason: String,
    pub voided_at: DateTime<Utc>,
}

pub fn can_transition(from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    matches!(
        (from, to),
        ("DRAFT", "ACTIVE" | "HOLD" | "BLOCKED" | "VOIDED")
            | ("ACTIVE", "HOLD" | "APPROVED" | "BLOCKED" | "VOIDED")
            | ("HOLD", "ACTIVE" | "APPROVED" | "BLOCKED" | "VOIDED")
            | ("APPROVED", "HOLD" | "BLOCKED" | "VOIDED")
            | ("BLOCKED", "HOLD" | "VOIDED")
    )
}

fn valid_status(status: &str) -> bool {
    matches!(
        status,
        "DRAFT" | "ACTIVE" | "HOLD" | "APPROVED" | "BLOCKED" | "VOIDED"
    )
}

fn normalize_hash(input: &str, code: &str) -> Result<String, AppError> {
    ensure_hex_64(input, code)
}

fn valid_net_wmt(input: &str) -> bool {
    input
        .parse::<f64>()
        .map(|value| value.is_finite() && value >= 0.0)
        .unwrap_or(false)
}

#[derive(Debug, sqlx::FromRow)]
struct LotLockRow {
    id: Uuid,
    status: String,
    curr_hash: String,
    effective_revision: i32,
}

#[derive(Debug, sqlx::FromRow)]
struct ExistingRevisionRow {
    lot_id: Uuid,
    rev_no: i32,
    rev_hash: String,
    pdf_sha256: String,
    eof_clean: bool,
    payload_jcs: Json<Value>,
    recorded_at: Option<DateTime<Utc>>,
    lot_code: String,
    lot_status: String,
    effective_revision: i32,
}

fn idempotent_outcome(existing: ExistingRevisionRow, payload: &RevisionPayload) -> RevisionOutcome {
    let payload_recorded_at = payload.recorded_at.unwrap_or_else(Utc::now);
    let skew_seconds = (Utc::now() - payload_recorded_at).num_seconds();
    RevisionOutcome {
        lot_code: existing.lot_code,
        lot_id: existing.lot_id,
        rev_no: existing.rev_no,
        effective_revision: existing.effective_revision,
        rev_hash: existing.rev_hash,
        status: existing.lot_status,
        idempotent: true,
        pdf_sha256: existing.pdf_sha256,
        eof_clean: existing.eof_clean,
        recorded_at: existing.recorded_at.unwrap_or(payload_recorded_at),
        clock_skew_seconds: skew_seconds,
        clock_skew_flagged: skew_seconds.abs() > CLOCK_SKEW_LIMIT_SECS,
        anchor: None,
    }
}

fn existing_outcome(existing: ExistingRevisionRow) -> RevisionOutcome {
    let recorded_at = existing.recorded_at.unwrap_or_else(Utc::now);
    let skew_seconds = (Utc::now() - recorded_at).num_seconds();
    RevisionOutcome {
        lot_code: existing.lot_code,
        lot_id: existing.lot_id,
        rev_no: existing.rev_no,
        effective_revision: existing.effective_revision,
        rev_hash: existing.rev_hash,
        status: existing.lot_status,
        idempotent: true,
        pdf_sha256: existing.pdf_sha256,
        eof_clean: existing.eof_clean,
        recorded_at,
        clock_skew_seconds: skew_seconds,
        clock_skew_flagged: skew_seconds.abs() > CLOCK_SKEW_LIMIT_SECS,
        anchor: None,
    }
}

async fn find_idempotent_revision(
    pool: &sqlx::PgPool,
    idempotency_key: Uuid,
) -> Result<Option<ExistingRevisionRow>, AppError> {
    Ok(sqlx::query_as::<_, ExistingRevisionRow>(
        r#"
        SELECT r.lot_id, r.rev_no, r.rev_hash::text, r.pdf_sha256::text, r.eof_clean,
               r.payload_jcs, r.recorded_at, l.lot_code, l.status AS lot_status,
               l.effective_revision
        FROM lot_revisions r
        JOIN lots l ON l.id = r.lot_id
        WHERE r.idempotency_key = $1
        "#,
    )
    .bind(idempotency_key)
    .fetch_optional(pool)
    .await?)
}

/// Apply a signed revision. Signature verification, idempotency, optimistic
/// concurrency (`parent_hash` == server head), the revision ledger write, the
/// lot head update and the audit proof all happen here.
pub async fn apply_revision(
    state: &AppState,
    actor: &AuthUser,
    payload_value: Value,
    device_sig_b64: &str,
    idempotency_key: Uuid,
    inspected_pdf: Option<(String, i64, bool)>,
) -> Result<RevisionOutcome, AppError> {
    let payload: RevisionPayload = serde_json::from_value(payload_value.clone()).map_err(|e| {
        AppError::bad_request(
            "INVALID_REVISION_PAYLOAD",
            format!("signed payload is missing required fields: {e}"),
        )
    })?;

    // SPEC ORDER: an idempotency-key retry returns the previous answer before
    // signature/passport checks. This keeps sync safe even if a device key was
    // revoked after the original record was accepted.
    if let Some(existing) = find_idempotent_revision(&state.db, idempotency_key).await? {
        let same_payload =
            canonical_value(&existing.payload_jcs.0)? == canonical_value(&payload_value)?;
        if existing.lot_code != payload.lot_code || !same_payload {
            return Err(AppError::conflict(
                "IDEMPOTENCY_KEY_REUSED",
                "idempotency_key was already used for a different revision payload",
            ));
        }
        return Ok(idempotent_outcome(existing, &payload));
    }

    let passport: Option<(Option<Vec<u8>>, String)> =
        sqlx::query_as("SELECT device_pubkey, status FROM passports WHERE id = $1")
            .bind(actor.passport_id)
            .fetch_optional(&state.db)
            .await?;
    let (device_pubkey, passport_status) = passport
        .ok_or_else(|| AppError::not_found("PASSPORT_NOT_FOUND", "passport does not exist"))?;
    let device_pubkey = device_pubkey.ok_or_else(|| {
        AppError::forbidden("PASSPORT_NOT_BOUND", "passport has no device signing key")
    })?;
    if passport_status != "ACTIVE" {
        return Err(AppError::forbidden(
            "PASSPORT_REVOKED",
            "passport is not active",
        ));
    }

    verify_canonical_signature_b64(&device_pubkey, &payload_value, device_sig_b64)?;

    if payload.lot_code.trim().is_empty() || payload.lot_code.len() > 128 {
        return Err(AppError::bad_request(
            "INVALID_LOT_CODE",
            "lot_code must be 1..128 characters",
        ));
    }
    if payload.rev_no < 0 {
        return Err(AppError::bad_request(
            "INVALID_REVISION",
            "rev_no must be >= 0",
        ));
    }
    if let Some(status) = &payload.status {
        if !valid_status(status) {
            return Err(AppError::bad_request(
                "INVALID_LOT_STATUS",
                "unknown lot status in payload",
            ));
        }
    }
    if let Some(net) = &payload.net_wmt {
        if !valid_net_wmt(net) {
            return Err(AppError::bad_request(
                "INVALID_NET_WMT",
                "net_wmt must be a non-negative decimal number",
            ));
        }
    }

    let (pdf_sha256, pdf_bytes, eof_clean) = match &inspected_pdf {
        Some((sha, bytes, clean)) => {
            if payload.pdf_bytes != 0 && payload.pdf_bytes != *bytes {
                return Err(AppError::unprocessable(
                    "PDF_SIZE_MISMATCH",
                    "inspected PDF byte length does not match the signed payload",
                ));
            }
            (sha.clone(), *bytes, *clean)
        }
        None => (
            normalize_hash(&payload.pdf_sha256, "INVALID_PDF_HASH")?,
            payload.pdf_bytes,
            payload.eof_clean,
        ),
    };
    if !eof_clean {
        return Err(AppError::unprocessable(
            "PDF_SHADOW_ATTACK",
            "PDF did not end cleanly at %%EOF; refusing to register tampered bytes",
        ));
    }
    if pdf_bytes < 0 {
        return Err(AppError::bad_request(
            "INVALID_PDF_SIZE",
            "pdf_bytes must be non-negative",
        ));
    }
    if pdf_sha256 != normalize_hash(&payload.pdf_sha256, "INVALID_PDF_HASH")? {
        return Err(AppError::unprocessable(
            "PDF_HASH_MISMATCH",
            "inspected PDF SHA-256 does not match the signed payload",
        ));
    }

    let recorded_at = payload.recorded_at.unwrap_or_else(Utc::now);
    let skew_seconds = (Utc::now() - recorded_at).num_seconds();
    let clock_skew_flagged = skew_seconds.abs() > CLOCK_SKEW_LIMIT_SECS;

    let device_sig = crate::crypto::ed25519::decode_signature_b64(device_sig_b64)?;
    let rev_hash = sha256_hex(&canonical_value(&payload_value)?);

    let mut tx = state.db.begin().await?;

    let existing = sqlx::query_as::<_, ExistingRevisionRow>(
        r#"
        SELECT r.lot_id, r.rev_no, r.rev_hash::text, r.pdf_sha256::text, r.eof_clean,
               r.payload_jcs, r.recorded_at, l.lot_code, l.status AS lot_status,
               l.effective_revision
        FROM lot_revisions r
        JOIN lots l ON l.id = r.lot_id
        WHERE r.idempotency_key = $1
        "#,
    )
    .bind(idempotency_key)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(existing) = existing {
        let same_payload =
            canonical_value(&existing.payload_jcs.0)? == canonical_value(&payload_value)?;
        if existing.lot_code != payload.lot_code || !same_payload {
            tx.rollback().await?;
            return Err(AppError::conflict(
                "IDEMPOTENCY_KEY_REUSED",
                "idempotency_key was already used for a different revision payload",
            ));
        }
        tx.rollback().await?;
        return Ok(idempotent_outcome(existing, &payload));
    }

    let lot = sqlx::query_as::<_, LotLockRow>(
        "SELECT id, status, curr_hash::text, effective_revision FROM lots WHERE lot_code = $1 FOR UPDATE",
    )
    .bind(&payload.lot_code)
    .fetch_optional(&mut *tx)
    .await?;

    let requested_parent = payload
        .parent_hash
        .as_deref()
        .map(|hash| normalize_hash(hash, "INVALID_PARENT_HASH"))
        .transpose()?
        .unwrap_or_else(|| GENESIS_HASH.to_string());

    let (lot_id, previous_status, new_status, parent_hash) = match &lot {
        Some(lot) => {
            if lot.status == "VOIDED" {
                tx.rollback().await?;
                return Err(AppError::conflict(
                    "LOT_VOIDED_IRREVERSIBLE",
                    "VOIDED lots can never accept new revisions",
                ));
            }
            if requested_parent != lot.curr_hash {
                let conflict_id = record_conflict(
                    &mut tx,
                    &payload.lot_code,
                    actor,
                    Some(&requested_parent),
                    Some(&lot.curr_hash),
                    &payload_value,
                )
                .await?;
                tx.commit().await?;
                return Err(AppError::conflict_with_details(
                    "SYNC_CONFLICT",
                    "server head moved; revision rejected to prevent silent overwrite",
                    serde_json::json!({
                        "conflict_id": conflict_id,
                        "lot_code": payload.lot_code,
                        "expected_parent_hash": requested_parent,
                        "server_head_hash": lot.curr_hash,
                    }),
                ));
            }
            if payload.rev_no != lot.effective_revision + 1 {
                tx.rollback().await?;
                return Err(AppError::conflict_with_details(
                    "REVISION_OUT_OF_ORDER",
                    "revision number does not follow the server's effective revision",
                    serde_json::json!({
                        "expected_rev_no": lot.effective_revision + 1,
                        "received_rev_no": payload.rev_no,
                    }),
                ));
            }

            let new_status = payload.status.clone().unwrap_or_else(|| lot.status.clone());
            if !can_transition(&lot.status, &new_status) {
                tx.rollback().await?;
                return Err(AppError::conflict_with_details(
                    "INVALID_LOT_TRANSITION",
                    "lot status transition is not permitted",
                    serde_json::json!({"from": lot.status, "to": new_status}),
                ));
            }
            (lot.id, lot.status.clone(), new_status, requested_parent)
        }
        None => {
            if payload.rev_no != 0 {
                tx.rollback().await?;
                return Err(AppError::conflict_with_details(
                    "REVISION_OUT_OF_ORDER",
                    "a new lot must start at revision 0",
                    serde_json::json!({"received_rev_no": payload.rev_no}),
                ));
            }
            if requested_parent != GENESIS_HASH {
                let conflict_id = record_conflict(
                    &mut tx,
                    &payload.lot_code,
                    actor,
                    Some(&requested_parent),
                    Some(GENESIS_HASH),
                    &payload_value,
                )
                .await?;
                tx.commit().await?;
                return Err(AppError::conflict_with_details(
                    "SYNC_CONFLICT",
                    "client expected a lot that does not exist on the server",
                    serde_json::json!({
                        "conflict_id": conflict_id,
                        "lot_code": payload.lot_code,
                        "expected_parent_hash": requested_parent,
                        "server_head_hash": GENESIS_HASH,
                    }),
                ));
            }
            let new_status = payload
                .status
                .clone()
                .unwrap_or_else(|| "ACTIVE".to_string());
            if !matches!(new_status.as_str(), "DRAFT" | "ACTIVE") {
                tx.rollback().await?;
                return Err(AppError::bad_request(
                    "INVALID_LOT_STATUS",
                    "a new lot must start in DRAFT or ACTIVE",
                ));
            }
            let id = Uuid::now_v7();
            sqlx::query(
                r#"
                INSERT INTO lots (id, lot_code, effective_revision, status, curr_hash, created_at, updated_at)
                VALUES ($1, $2, -1, 'DRAFT', $3, NOW(), NOW())
                "#,
            )
            .bind(id)
            .bind(&payload.lot_code)
            .bind(GENESIS_HASH)
            .execute(&mut *tx)
            .await?;
            (
                id,
                "DRAFT".to_string(),
                new_status,
                GENESIS_HASH.to_string(),
            )
        }
    };

    let revision_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO lot_revisions (
            id, lot_id, rev_no, parent_hash, rev_hash, pdf_sha256, pdf_bytes, eof_clean,
            payload_jcs, signer_passport_id, device_sig, idempotency_key, recorded_at
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
        "#,
    )
    .bind(revision_id)
    .bind(lot_id)
    .bind(payload.rev_no)
    .bind(&parent_hash)
    .bind(&rev_hash)
    .bind(&pdf_sha256)
    .bind(pdf_bytes)
    .bind(eof_clean)
    .bind(Json(payload_value.clone()))
    .bind(actor.passport_id)
    .bind(device_sig.to_bytes().to_vec())
    .bind(idempotency_key)
    .bind(recorded_at)
    .execute(&mut *tx)
    .await?;

    let updated = sqlx::query(
        r#"
        UPDATE lots
        SET effective_revision = $2,
            curr_hash = $3,
            status = $4,
            net_wmt = COALESCE(CAST($5 AS NUMERIC), net_wmt),
            truck_plate = COALESCE($6, truck_plate),
            updated_at = NOW()
        WHERE id = $1 AND curr_hash = $7
        "#,
    )
    .bind(lot_id)
    .bind(payload.rev_no)
    .bind(&rev_hash)
    .bind(&new_status)
    .bind(&payload.net_wmt)
    .bind(&payload.truck_plate)
    .bind(&parent_hash)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() != 1 {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "SYNC_CONFLICT",
            "server head changed while applying the revision",
        ));
    }

    let event = AuditEvent::new(
        "LOT_REVISION_ACCEPTED",
        Some(payload.lot_code.clone()),
        serde_json::json!({
            "lot_code": payload.lot_code,
            "rev_no": payload.rev_no,
            "rev_hash": rev_hash,
            "pdf_sha256": pdf_sha256,
            "eof_clean": eof_clean,
            "status_from": previous_status,
            "status_to": new_status,
            "clock_skew_seconds": skew_seconds,
            "clock_skew_flagged": clock_skew_flagged,
            "idempotency_key": idempotency_key,
        }),
    )
    .actor(Some(actor.passport_id), Some(actor.role.as_str()));
    append_in_tx(&mut tx, &event).await?;

    if clock_skew_flagged {
        let skew_event = AuditEvent::new(
            "CLOCK_SKEW_FLAGGED",
            Some(payload.lot_code.clone()),
            serde_json::json!({
                "lot_code": payload.lot_code,
                "rev_no": payload.rev_no,
                "clock_skew_seconds": skew_seconds,
                "limit_seconds": CLOCK_SKEW_LIMIT_SECS,
            }),
        )
        .actor(Some(actor.passport_id), Some(actor.role.as_str()));
        append_in_tx(&mut tx, &skew_event).await?;
    }

    tx.commit().await?;

    let anchor = state.anchor.anchor_hash(&rev_hash);

    Ok(RevisionOutcome {
        lot_code: payload.lot_code,
        lot_id,
        rev_no: payload.rev_no,
        effective_revision: payload.rev_no,
        rev_hash,
        status: new_status,
        idempotent: false,
        pdf_sha256,
        eof_clean,
        recorded_at,
        clock_skew_seconds: skew_seconds,
        clock_skew_flagged,
        anchor,
    })
}

/// Register a PDF hash from the web portal. Browsers must never hold a
/// passport device key (zero client-side secrets), so this trusted-server path
/// records the revision under the QR-approved web session instead of a device
/// signature. The audit chain still attributes the event to the employee and
/// the revision remains part of the append-only ledger.
pub async fn apply_portal_revision(
    state: &AppState,
    actor: &AuthUser,
    lot_code: &str,
    pdf_sha256: &str,
    pdf_bytes: i64,
    eof_clean: bool,
    idempotency_key: Uuid,
) -> Result<RevisionOutcome, AppError> {
    let pdf_sha256 = normalize_hash(pdf_sha256, "INVALID_PDF_HASH")?;
    if lot_code.trim().is_empty() || lot_code.len() > 128 {
        return Err(AppError::bad_request(
            "INVALID_LOT_CODE",
            "lot_code must be 1..128 characters",
        ));
    }
    if pdf_bytes < 0 {
        return Err(AppError::bad_request(
            "INVALID_PDF_SIZE",
            "pdf_bytes must be non-negative",
        ));
    }
    if !eof_clean {
        return Err(AppError::unprocessable(
            "PDF_SHADOW_ATTACK",
            "PDF did not end cleanly at %%EOF; refusing to register tampered bytes",
        ));
    }

    // A retried portal submission must return the original answer even after
    // the lot head has advanced.
    if let Some(existing) = find_idempotent_revision(&state.db, idempotency_key).await? {
        if existing.lot_code == lot_code && existing.pdf_sha256.eq_ignore_ascii_case(&pdf_sha256) {
            return Ok(existing_outcome(existing));
        }
        return Err(AppError::conflict(
            "IDEMPOTENCY_KEY_REUSED",
            "idempotency_key was already used for a different revision payload",
        ));
    }

    let mut tx = state.db.begin().await?;
    let lot: Option<(Uuid, String, String, i32)> = sqlx::query_as(
        "SELECT id, status, curr_hash::text, effective_revision FROM lots WHERE lot_code = $1 FOR UPDATE",
    )
    .bind(lot_code)
    .fetch_optional(&mut *tx)
    .await?;
    let (lot_id, status, parent_hash, effective_revision) = lot.ok_or_else(|| {
        AppError::not_found(
            "LOT_NOT_FOUND",
            "lot does not exist; create it from a signed device first",
        )
    })?;
    if status == "VOIDED" {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "LOT_VOIDED_IRREVERSIBLE",
            "VOIDED lots can never accept new revisions",
        ));
    }

    let rev_no = effective_revision + 1;
    let recorded_at = Utc::now();
    let payload_value = serde_json::json!({
        "lotCode": lot_code,
        "revNo": rev_no,
        "parentHash": parent_hash,
        "pdfSha256": pdf_sha256,
        "pdfBytes": pdf_bytes,
        "eofClean": eof_clean,
        "recordedAt": recorded_at,
        "status": status,
        "data": {
            "source": "web-portal",
            "actorPassportId": actor.passport_id,
        },
    });
    let rev_hash = sha256_hex(&canonical_value(&payload_value)?);

    let revision_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO lot_revisions (
            id, lot_id, rev_no, parent_hash, rev_hash, pdf_sha256, pdf_bytes, eof_clean,
            payload_jcs, signer_passport_id, device_sig, idempotency_key, recorded_at
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
        "#,
    )
    .bind(revision_id)
    .bind(lot_id)
    .bind(rev_no)
    .bind(&parent_hash)
    .bind(&rev_hash)
    .bind(&pdf_sha256)
    .bind(pdf_bytes)
    .bind(eof_clean)
    .bind(Json(payload_value.clone()))
    .bind(actor.passport_id)
    .bind(Option::<Vec<u8>>::None)
    .bind(idempotency_key)
    .bind(recorded_at)
    .execute(&mut *tx)
    .await?;

    let updated = sqlx::query(
        r#"
        UPDATE lots
        SET effective_revision = $2,
            curr_hash = $3,
            updated_at = NOW()
        WHERE id = $1 AND curr_hash = $4
        "#,
    )
    .bind(lot_id)
    .bind(rev_no)
    .bind(&rev_hash)
    .bind(&parent_hash)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() != 1 {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "SYNC_CONFLICT",
            "server head changed while applying the portal revision",
        ));
    }

    let event = AuditEvent::new(
        "LOT_PORTAL_REVISION_ACCEPTED",
        Some(lot_code.to_string()),
        serde_json::json!({
            "lot_code": lot_code,
            "rev_no": rev_no,
            "rev_hash": rev_hash,
            "pdf_sha256": pdf_sha256,
            "eof_clean": eof_clean,
            "portal_attested": true,
            "idempotency_key": idempotency_key,
        }),
    )
    .actor(Some(actor.passport_id), Some(actor.role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    let anchor = state.anchor.anchor_hash(&rev_hash);

    Ok(RevisionOutcome {
        lot_code: lot_code.to_string(),
        lot_id,
        rev_no,
        effective_revision: rev_no,
        rev_hash,
        status,
        idempotent: false,
        pdf_sha256,
        eof_clean,
        recorded_at,
        clock_skew_seconds: 0,
        clock_skew_flagged: false,
        anchor,
    })
}

async fn record_conflict(
    tx: &mut Transaction<'_, Postgres>,
    lot_code: &str,
    actor: &AuthUser,
    expected: Option<&str>,
    server: Option<&str>,
    payload: &Value,
) -> Result<Uuid, AppError> {
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO sync_conflicts
            (id, lot_code, passport_id, expected_parent_hash, server_head_hash, rejected_payload)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(lot_code)
    .bind(actor.passport_id)
    .bind(expected)
    .bind(server)
    .bind(Json(payload.clone()))
    .execute(&mut **tx)
    .await?;

    let event = AuditEvent::new(
        "SYNC_CONFLICT_RECORDED",
        Some(lot_code.to_string()),
        serde_json::json!({
            "conflict_id": id,
            "lot_code": lot_code,
            "expected_parent_hash": expected,
            "server_head_hash": server,
        }),
    )
    .actor(Some(actor.passport_id), Some(actor.role.as_str()));
    append_in_tx(tx, &event).await?;
    Ok(id)
}

pub async fn list_lots(
    state: &AppState,
    status: Option<&str>,
    query: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<LotList, AppError> {
    let limit = limit.clamp(1, 200);
    let offset = offset.max(0);
    if let Some(status) = status {
        if !valid_status(status) {
            return Err(AppError::bad_request(
                "INVALID_LOT_STATUS",
                "unknown lot status filter",
            ));
        }
    }

    let rows = sqlx::query_as::<_, LotSummary>(
        r#"
        SELECT l.id,
               l.lot_code,
               l.effective_revision,
               l.status,
               l.curr_hash::text AS curr_hash,
               l.net_wmt::text AS net_wmt,
               l.truck_plate,
               l.updated_at,
               r.pdf_sha256::text AS pdf_sha256,
               r.recorded_at
        FROM lots l
        LEFT JOIN lot_revisions r
               ON r.lot_id = l.id AND r.rev_no = l.effective_revision
        WHERE ($1::text IS NULL OR l.status = $1)
          AND ($2::text IS NULL OR l.lot_code ILIKE '%' || $2 || '%')
        ORDER BY l.updated_at DESC
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(status)
    .bind(query)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    Ok(LotList {
        items: rows,
        limit,
        offset,
    })
}

/// Full revision history for one lot, newest first. The portal uses this for
/// the detail inspector and to derive the next `Rev.N`.
pub async fn list_revisions(
    state: &AppState,
    lot_code: &str,
) -> Result<Vec<RevisionView>, AppError> {
    let lot_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM lots WHERE lot_code = $1")
        .bind(lot_code)
        .fetch_optional(&state.db)
        .await?;
    if lot_id.is_none() {
        return Err(AppError::not_found("LOT_NOT_FOUND", "lot does not exist"));
    }

    let rows = sqlx::query_as::<_, RevisionView>(
        r#"
        SELECT r.rev_no,
               r.rev_hash::text AS rev_hash,
               r.pdf_sha256::text AS pdf_sha256,
               r.pdf_bytes,
               r.eof_clean,
               COALESCE(r.recorded_at, r.created_at) AS created_at
        FROM lot_revisions r
        JOIN lots l ON l.id = r.lot_id
        WHERE l.lot_code = $1
        ORDER BY r.rev_no DESC
        "#,
    )
    .bind(lot_code)
    .fetch_all(&state.db)
    .await?;

    Ok(rows)
}

pub async fn export_decision(
    state: &AppState,
    actor: &AuthUser,
    lot_code: &str,
    decision: ExportDecision,
    note: Option<&str>,
) -> Result<ExportOutcome, AppError> {
    let mut tx = state.db.begin().await?;
    let lot: Option<(String, i32, String)> = sqlx::query_as(
        "SELECT status, effective_revision, curr_hash::text FROM lots WHERE lot_code = $1 FOR UPDATE",
    )
    .bind(lot_code)
    .fetch_optional(&mut *tx)
    .await?;

    let (previous_status, effective_revision, curr_hash) =
        lot.ok_or_else(|| AppError::not_found("LOT_NOT_FOUND", "lot does not exist"))?;

    if previous_status == "VOIDED" {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "LOT_VOIDED_IRREVERSIBLE",
            "VOIDED lots can never be approved, held or unblocked",
        ));
    }
    if decision == ExportDecision::Approve && effective_revision < 0 {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "LOT_EMPTY",
            "cannot approve a lot without any registered revision",
        ));
    }

    let target = decision.target_status();
    if !can_transition(&previous_status, target) {
        tx.rollback().await?;
        return Err(AppError::conflict_with_details(
            "INVALID_LOT_TRANSITION",
            "export decision is not a legal status transition",
            serde_json::json!({"from": previous_status, "to": target}),
        ));
    }

    sqlx::query("UPDATE lots SET status = $2, updated_at = NOW() WHERE lot_code = $1")
        .bind(lot_code)
        .bind(target)
        .execute(&mut *tx)
        .await?;

    let event = AuditEvent::new(
        "LOT_EXPORT_DECISION",
        Some(lot_code.to_string()),
        serde_json::json!({
            "lot_code": lot_code,
            "decision": decision,
            "status_from": previous_status,
            "status_to": target,
            "note": note,
        }),
    )
    .actor(Some(actor.passport_id), Some(actor.role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    Ok(ExportOutcome {
        lot_code: lot_code.to_string(),
        decision,
        previous_status,
        status: target.to_string(),
        effective_revision,
        curr_hash,
    })
}

pub async fn void_lot(
    state: &AppState,
    actor: &AuthUser,
    lot_code: &str,
    reason: &str,
) -> Result<VoidOutcome, AppError> {
    if reason.trim().is_empty() || reason.len() > 512 {
        return Err(AppError::bad_request(
            "INVALID_VOID_REASON",
            "void reason must be 1..512 characters",
        ));
    }

    let mut tx = state.db.begin().await?;
    let lot: Option<(String, i32)> = sqlx::query_as(
        "SELECT status, effective_revision FROM lots WHERE lot_code = $1 FOR UPDATE",
    )
    .bind(lot_code)
    .fetch_optional(&mut *tx)
    .await?;
    let (previous_status, effective_revision) =
        lot.ok_or_else(|| AppError::not_found("LOT_NOT_FOUND", "lot does not exist"))?;
    if previous_status == "VOIDED" {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "LOT_VOIDED_IRREVERSIBLE",
            "lot is already voided; voiding is permanent",
        ));
    }

    let voided_at = Utc::now();
    sqlx::query(
        "UPDATE lots SET status = 'VOIDED', voided_at = $2, voided_reason = $3, updated_at = NOW() WHERE lot_code = $1",
    )
    .bind(lot_code)
    .bind(voided_at)
    .bind(reason)
    .execute(&mut *tx)
    .await?;

    let event = AuditEvent::new(
        "LOT_VOIDED",
        Some(lot_code.to_string()),
        serde_json::json!({
            "lot_code": lot_code,
            "status_from": previous_status,
            "reason": reason,
            "effective_revision": effective_revision,
        }),
    )
    .actor(Some(actor.passport_id), Some(actor.role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    Ok(VoidOutcome {
        lot_code: lot_code.to_string(),
        previous_status,
        status: "VOIDED".into(),
        reason: reason.to_string(),
        voided_at,
    })
}

pub async fn verify_pdf_hash(
    state: &AppState,
    sha256: &str,
    lot_code: Option<&str>,
) -> Result<PdfVerifyResult, AppError> {
    let sha = normalize_hash(sha256, "INVALID_PDF_HASH")?;

    let rows: Vec<(String, i32, bool, String, i32)> = sqlx::query_as(
        r#"
        SELECT l.lot_code, r.rev_no, r.eof_clean, l.status, l.effective_revision
        FROM lot_revisions r
        JOIN lots l ON l.id = r.lot_id
        WHERE r.pdf_sha256 = $1
          AND ($2::text IS NULL OR l.lot_code = $2)
        ORDER BY r.created_at DESC
        LIMIT 20
        "#,
    )
    .bind(&sha)
    .bind(lot_code)
    .fetch_all(&state.db)
    .await?;

    let now = Utc::now();
    if rows.is_empty() {
        return Ok(PdfVerifyResult {
            status: "TAMPERED".into(),
            sha256: sha,
            lot_code: lot_code.map(ToOwned::to_owned),
            rev_no: None,
            effective_revision: None,
            checked_at: now,
            reason: "no registered revision carries this SHA-256".into(),
        });
    }

    if let Some((code, rev_no, _, _, effective)) = rows.iter().find(|row| row.3 == "VOIDED") {
        return Ok(PdfVerifyResult {
            status: "VOIDED".into(),
            sha256: sha,
            lot_code: Some(code.clone()),
            rev_no: Some(*rev_no),
            effective_revision: Some(*effective),
            checked_at: now,
            reason: "the lot carrying this PDF has been irreversibly voided".into(),
        });
    }

    if let Some((code, rev_no, true, _, effective)) =
        rows.iter().find(|row| row.1 == row.4 && row.2)
    {
        return Ok(PdfVerifyResult {
            status: "VERIFIED".into(),
            sha256: sha,
            lot_code: Some(code.clone()),
            rev_no: Some(*rev_no),
            effective_revision: Some(*effective),
            checked_at: now,
            reason: "hash matches the effective revision and the PDF ended cleanly".into(),
        });
    }

    if let Some((code, rev_no, _, _, effective)) = rows.first() {
        return Ok(PdfVerifyResult {
            status: "SUPERSEDED".into(),
            sha256: sha,
            lot_code: Some(code.clone()),
            rev_no: Some(*rev_no),
            effective_revision: Some(*effective),
            checked_at: now,
            reason: "hash is authentic but belongs to an older revision".into(),
        });
    }

    Ok(PdfVerifyResult {
        status: "TAMPERED".into(),
        sha256: sha,
        lot_code: lot_code.map(ToOwned::to_owned),
        rev_no: None,
        effective_revision: None,
        checked_at: now,
        reason: "revision failed the PDF integrity checks".into(),
    })
}

pub async fn resolve_conflict(
    state: &AppState,
    actor: &AuthUser,
    conflict_id: Uuid,
    resolution: &str,
    note: Option<&str>,
) -> Result<ConflictView, AppError> {
    if resolution.trim().is_empty() || resolution.len() > 64 {
        return Err(AppError::bad_request(
            "INVALID_RESOLUTION",
            "resolution must be 1..64 characters",
        ));
    }

    let mut tx = state.db.begin().await?;
    let row: Option<(
        Uuid,
        String,
        Option<String>,
        Option<DateTime<Utc>>,
        DateTime<Utc>,
    )> = sqlx::query_as(
        r#"
        SELECT id, lot_code, resolution, resolved_at, created_at
        FROM sync_conflicts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(conflict_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (id, lot_code, existing_resolution, resolved_at, created_at) = row
        .ok_or_else(|| AppError::not_found("CONFLICT_NOT_FOUND", "sync conflict does not exist"))?;
    if resolved_at.is_some() {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "CONFLICT_ALREADY_RESOLVED",
            "sync conflict has already been resolved",
        ));
    }

    let resolved_at = Utc::now();
    sqlx::query(
        r#"
        UPDATE sync_conflicts
        SET resolution = $2, resolution_note = $3, resolved_by = $4, resolved_at = $5
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(resolution)
    .bind(note)
    .bind(actor.passport_id)
    .bind(resolved_at)
    .execute(&mut *tx)
    .await?;

    let event = AuditEvent::new(
        "SYNC_CONFLICT_RESOLVED",
        Some(lot_code.clone()),
        serde_json::json!({
            "conflict_id": id,
            "lot_code": lot_code,
            "resolution": resolution,
            "previous_resolution": existing_resolution,
        }),
    )
    .actor(Some(actor.passport_id), Some(actor.role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    Ok(ConflictView {
        id,
        lot_code,
        status: "RESOLVED".into(),
        resolution: Some(resolution.to_string()),
        resolution_note: note.map(ToOwned::to_owned),
        resolved_at: Some(resolved_at),
        created_at,
    })
}

/// Verify that a role may create revisions. Kept next to the domain rules.
pub fn role_can_write_revision(role: Role) -> bool {
    matches!(
        role,
        Role::LabAuditor | Role::Weighbridge | Role::Admin | Role::SecurityAdmin
    )
}

/// Verify that a role may make export decisions.
pub fn role_can_decide_export(role: Role) -> bool {
    matches!(role, Role::CustomsBuyer | Role::Admin | Role::SecurityAdmin)
}

/// Verify that a role may resolve sync conflicts.
pub fn role_can_resolve_conflict(role: Role) -> bool {
    matches!(role, Role::LabAuditor | Role::Admin | Role::SecurityAdmin)
}

/// A helper used by tests and the sync engine to construct the genesis parent.
pub fn genesis_parent() -> &'static str {
    GENESIS_HASH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_are_conservative() {
        assert!(can_transition("DRAFT", "ACTIVE"));
        assert!(can_transition("ACTIVE", "APPROVED"));
        assert!(!can_transition("APPROVED", "ACTIVE"));
        assert!(!can_transition("VOIDED", "ACTIVE"));
        assert!(can_transition("VOIDED", "VOIDED"));
    }

    #[test]
    fn role_gates_match_spec() {
        assert!(role_can_write_revision(Role::LabAuditor));
        assert!(!role_can_write_revision(Role::CustomsBuyer));
        assert!(role_can_decide_export(Role::CustomsBuyer));
        assert!(role_can_resolve_conflict(Role::LabAuditor));
        assert!(!role_can_resolve_conflict(Role::Operator));
    }
}
