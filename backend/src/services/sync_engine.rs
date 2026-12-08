use crate::error::AppError;
use crate::middleware::auth_jwt::AuthUser;
use crate::services::lot_service::{apply_revision, role_can_write_revision, RevisionOutcome};
use crate::state::AppState;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

/// One record from the mobile/desktop SQLite outbox. The signed `payload` is
/// verified exactly as received; the wrapper fields are not part of the
/// signature so idempotency and PDF inspection stay server-controlled.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRecord {
    pub idempotency_key: Uuid,
    #[serde(alias = "payload_jcs")]
    pub payload: Value,
    pub device_sig: String,
    /// Optional raw PDF for server-side 1-byte inspection. If present, its
    /// SHA-256 must match `payload.pdfSha256`.
    #[serde(default)]
    pub pdf_base64: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPushRequest {
    pub records: Vec<SyncRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPushResult {
    pub processed: usize,
    pub idempotent: usize,
    pub accepted: Vec<RevisionOutcome>,
    pub server_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPullResult {
    pub cursor: DateTime<Utc>,
    pub server_utc: DateTime<Utc>,
    pub delta: Vec<Value>,
    pub crl: Vec<Value>,
}

/// Batch FIFO processor. A conflict aborts the batch with 409 after the
/// `sync_conflicts` row and audit event have been committed.
pub async fn process_push(
    state: &AppState,
    actor: &AuthUser,
    request: SyncPushRequest,
) -> Result<SyncPushResult, AppError> {
    if request.records.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_SYNC_BATCH",
            "records must contain at least one outbox item",
        ));
    }
    if request.records.len() > state.cfg.max_sync_batch {
        return Err(AppError::bad_request(
            "SYNC_BATCH_TOO_LARGE",
            format!(
                "at most {} records are allowed per request",
                state.cfg.max_sync_batch
            ),
        ));
    }
    if !role_can_write_revision(actor.role) {
        return Err(AppError::forbidden(
            "RBAC_DENIED",
            "this role may not write lot revisions",
        ));
    }

    let mut accepted = Vec::with_capacity(request.records.len());
    let mut idempotent = 0usize;

    for record in request.records {
        let inspected = match record.pdf_base64.as_deref() {
            Some(encoded) => {
                let bytes = decode_pdf(encoded)?;
                let report = crate::crypto::pdf_guard::guard_pdf(&bytes)?;
                let eof_clean = report.has_clean_eof;
                Some((report.sha256, bytes.len() as i64, eof_clean))
            }
            None => None,
        };

        let outcome = apply_revision(
            state,
            actor,
            record.payload,
            &record.device_sig,
            record.idempotency_key,
            inspected,
        )
        .await?;
        if outcome.idempotent {
            idempotent += 1;
        }
        accepted.push(outcome);
    }

    Ok(SyncPushResult {
        processed: accepted.len(),
        idempotent,
        accepted,
        server_utc: Utc::now(),
    })
}

fn decode_pdf(encoded: &str) -> Result<Vec<u8>, AppError> {
    STANDARD
        .decode(encoded)
        .or_else(|_| URL_SAFE_NO_PAD.decode(encoded))
        .map_err(|_| AppError::bad_request("INVALID_PDF_ENCODING", "pdfBase64 is not valid base64"))
}

/// Cursor-based delta. The cursor is a server UTC timestamp; clients persist
/// it and send it back on the next pull.
pub async fn pull(
    state: &AppState,
    actor: &AuthUser,
    cursor: Option<DateTime<Utc>>,
) -> Result<SyncPullResult, AppError> {
    // Capture the upper bound before reading so updates that land while the
    // response is being built are not lost: the next pull starts after `now`.
    let now = Utc::now();
    let cursor = cursor.unwrap_or_else(|| now - chrono::Duration::days(30));
    if cursor > now + chrono::Duration::minutes(5) {
        return Err(AppError::bad_request(
            "INVALID_CURSOR",
            "cursor is too far in the future",
        ));
    }

    let lots = sqlx::query(
        r#"
        SELECT lot_code, status, curr_hash::text, effective_revision, net_wmt::text, truck_plate, updated_at
        FROM lots
        WHERE updated_at > $1 AND updated_at <= $2
        ORDER BY updated_at ASC
        LIMIT 200
        "#,
    )
    .bind(cursor)
    .bind(now)
    .fetch_all(&state.db)
    .await?;
    let lots_truncated = lots.len() == 200;

    let mut newest = cursor;
    let mut delta = Vec::with_capacity(lots.len());
    for row in lots {
        let updated_at: DateTime<Utc> = row.get("updated_at");
        newest = newest.max(updated_at);
        delta.push(serde_json::json!({
            "lotCode": row.get::<String, _>("lot_code"),
            "status": row.get::<String, _>("status"),
            "currHash": row.get::<String, _>("curr_hash"),
            "effectiveRevision": row.get::<i32, _>("effective_revision"),
            "netWmt": row.get::<Option<String>, _>("net_wmt"),
            "truckPlate": row.get::<Option<String>, _>("truck_plate"),
            "updatedAt": updated_at,
        }));
    }

    let revoked = sqlx::query(
        r#"
        SELECT id, contract_no, updated_at
        FROM passports
        WHERE status = 'REVOKED' AND org_id = $1 AND updated_at > $2 AND updated_at <= $3
        ORDER BY updated_at ASC
        LIMIT 200
        "#,
    )
    .bind(actor.org_id)
    .bind(cursor)
    .bind(now)
    .fetch_all(&state.db)
    .await?;
    let revoked_truncated = revoked.len() == 200;

    let mut crl = Vec::with_capacity(revoked.len());
    for row in revoked {
        let revoked_at: DateTime<Utc> = row.get("updated_at");
        newest = newest.max(revoked_at);
        crl.push(serde_json::json!({
            "passportId": row.get::<Uuid, _>("id"),
            "contractNo": row.get::<String, _>("contract_no"),
            "revokedAt": revoked_at,
        }));
    }

    // If a page was full, resume from the newest emitted row (with a one
    // microsecond overlap for timestamp ties). Otherwise everything up to
    // `now` was delivered and the cursor can advance to `now` exactly.
    let next_cursor = if lots_truncated || revoked_truncated {
        newest - chrono::Duration::microseconds(1)
    } else {
        now
    };

    Ok(SyncPullResult {
        cursor: next_cursor,
        server_utc: now,
        delta,
        crl,
    })
}
