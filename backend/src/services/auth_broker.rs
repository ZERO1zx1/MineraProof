use crate::crypto::ed25519::{canonical_json, sha256_bytes, verify_signature_b64, GENESIS_HASH};
use crate::error::AppError;
use crate::middleware::rbac::Role;
use crate::services::audit_chain::{append_in_tx, AuditEvent};
use crate::state::AppState;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Duration, Utc};
use rand::{rngs::OsRng, RngCore};
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChallengeRow {
    pub jti: Uuid,
    pub target_client: String,
    pub desktop_fp: Option<String>,
    pub match_code: String,
    pub nonce: Vec<u8>,
    pub state: String,
    pub passport_id: Option<Uuid>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub consumed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeInfo {
    pub jti: Uuid,
    pub target_client: String,
    pub match_code: String,
    pub nonce_b64: String,
    pub expires_at: DateTime<Utc>,
    pub ttl_seconds: i64,
    /// Payload encoded in the QR code. It intentionally does not include the
    /// match code: the human must compare the code on the phone with the code
    /// shown on the desktop to defeat remote quishing.
    pub qr_payload: String,
}

impl ChallengeInfo {
    pub fn from_row(row: &ChallengeRow, ttl_seconds: i64) -> Self {
        let nonce_b64 = URL_SAFE_NO_PAD.encode(&row.nonce);
        let qr = canonical_json(&serde_json::json!({
            "v": 1,
            "typ": "mineraproof-remote-login",
            "jti": row.jti,
            "nonce": nonce_b64,
            "exp": row.expires_at.timestamp(),
        }))
        .unwrap_or_default();
        Self {
            jti: row.jti,
            target_client: row.target_client.clone(),
            match_code: row.match_code.clone(),
            nonce_b64,
            expires_at: row.expires_at,
            ttl_seconds,
            qr_payload: URL_SAFE_NO_PAD.encode(qr),
        }
    }
}

/// Create a 60-second, single-use login challenge for a desktop or web client.
pub async fn create_challenge(
    state: &AppState,
    target_client: &str,
    desktop_fp: Option<String>,
) -> Result<ChallengeInfo, AppError> {
    if !matches!(target_client, "DESKTOP" | "WEB") {
        return Err(AppError::bad_request(
            "INVALID_TARGET_CLIENT",
            "target_client must be DESKTOP or WEB",
        ));
    }

    let jti = Uuid::now_v7();
    let mut code_bytes = [0u8; 4];
    OsRng.fill_bytes(&mut code_bytes);
    let match_code = format!("{:03}", u32::from_be_bytes(code_bytes) % 1000);
    let mut nonce = vec![0u8; 16];
    OsRng.fill_bytes(&mut nonce);
    let expires_at = Utc::now() + Duration::seconds(state.cfg.challenge_ttl_secs);

    sqlx::query(
        r#"
        INSERT INTO login_challenges
            (jti, target_client, desktop_fp, match_code, nonce, state, expires_at)
        VALUES ($1, $2, $3, $4, $5, 'PENDING', $6)
        "#,
    )
    .bind(jti)
    .bind(target_client)
    .bind(&desktop_fp)
    .bind(&match_code)
    .bind(&nonce)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    let row = ChallengeRow {
        jti,
        target_client: target_client.to_string(),
        desktop_fp,
        match_code,
        nonce,
        state: "PENDING".into(),
        passport_id: None,
        expires_at,
        created_at: Utc::now(),
        approved_at: None,
        consumed_at: None,
    };
    let info = ChallengeInfo::from_row(&row, state.cfg.challenge_ttl_secs);

    // Wake every connected mobile client. The match code is deliberately NOT
    // pushed to the phone; the operator must read it off the desktop screen.
    let notification = serde_json::json!({
        "type": "LOGIN_REQUEST",
        "jti": info.jti,
        "targetClient": info.target_client,
        "nonce": info.nonce_b64,
        "expiresAt": info.expires_at,
    })
    .to_string();
    state.ws_hub.publish("mobile", notification).await;

    Ok(info)
}

pub async fn get_challenge(state: &AppState, jti: Uuid) -> Result<ChallengeRow, AppError> {
    sqlx::query_as::<_, ChallengeRow>(
        r#"
        SELECT jti, target_client, desktop_fp, match_code, nonce, state, passport_id,
               expires_at, created_at, approved_at, consumed_at
        FROM login_challenges
        WHERE jti = $1
        "#,
    )
    .bind(jti)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("CHALLENGE_NOT_FOUND", "login challenge does not exist"))
}

/// Approve a challenge from the mobile app. The signature covers the exact
/// byte string `jti || nonce || match_code` as required by the protocol.
pub async fn approve(
    state: &AppState,
    passport_id: Uuid,
    role: Role,
    jti: Uuid,
    match_code: &str,
    signature_b64: &str,
) -> Result<String, AppError> {
    if match_code.len() != 3 || !match_code.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::bad_request(
            "INVALID_MATCH_CODE",
            "match_code must be exactly three digits",
        ));
    }

    let mut tx = state.db.begin().await?;
    let challenge = sqlx::query_as::<_, ChallengeRow>(
        r#"
        SELECT jti, target_client, desktop_fp, match_code, nonce, state, passport_id,
               expires_at, created_at, approved_at, consumed_at
        FROM login_challenges
        WHERE jti = $1
        FOR UPDATE
        "#,
    )
    .bind(jti)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("CHALLENGE_NOT_FOUND", "login challenge does not exist"))?;

    if challenge.state != "PENDING" {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "CHALLENGE_NOT_PENDING",
            "login challenge is no longer pending",
        ));
    }
    if challenge.expires_at <= Utc::now() {
        sqlx::query("UPDATE login_challenges SET state = 'EXPIRED' WHERE jti = $1")
            .bind(jti)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Err(AppError::conflict(
            "CHALLENGE_EXPIRED",
            "login challenge has expired",
        ));
    }
    if !crate::crypto::ed25519::constant_time_eq(
        challenge.match_code.as_bytes(),
        match_code.as_bytes(),
    ) {
        // Do not consume the challenge on a typo; the user can retry within the
        // 60 second window, but every failed attempt is audit-visible.
        let event = AuditEvent::new(
            "REMOTE_LOGIN_MATCH_CODE_MISMATCH",
            Some(jti.to_string()),
            serde_json::json!({"jti": jti, "client_type": challenge.target_client}),
        )
        .actor(Some(passport_id), Some(role.as_str()));
        append_in_tx(&mut tx, &event).await?;
        tx.commit().await?;
        return Err(AppError::unprocessable(
            "MATCH_CODE_MISMATCH",
            "the three-digit code does not match the desktop challenge",
        ));
    }

    let device_pubkey: Vec<u8> = sqlx::query_scalar(
        "SELECT device_pubkey FROM passports WHERE id = $1 AND status = 'ACTIVE'",
    )
    .bind(passport_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten()
    .ok_or_else(|| {
        AppError::forbidden("PASSPORT_NOT_BOUND", "passport has no active device key")
    })?;

    let mut message = Vec::new();
    message.extend_from_slice(jti.to_string().as_bytes());
    message.extend_from_slice(&challenge.nonce);
    message.extend_from_slice(match_code.as_bytes());
    verify_signature_b64(&device_pubkey, &message, signature_b64).map_err(|_| {
        AppError::unprocessable(
            "INVALID_LOGIN_SIGNATURE",
            "mobile approval signature failed strict Ed25519 verification",
        )
    })?;

    let mut ticket_raw = [0u8; 32];
    OsRng.fill_bytes(&mut ticket_raw);
    let ticket = URL_SAFE_NO_PAD.encode(ticket_raw);
    let ticket_hash = sha256_bytes(ticket.as_bytes()).to_vec();

    sqlx::query(
        r#"
        UPDATE login_challenges
        SET state = 'APPROVED', ticket_hash = $2, passport_id = $3, approved_at = NOW()
        WHERE jti = $1 AND state = 'PENDING'
        "#,
    )
    .bind(jti)
    .bind(&ticket_hash)
    .bind(passport_id)
    .execute(&mut *tx)
    .await?;

    let event = AuditEvent::new(
        "REMOTE_LOGIN_APPROVED",
        Some(jti.to_string()),
        serde_json::json!({
            "jti": jti,
            "client_type": challenge.target_client,
            "match_code_verified": true,
        }),
    )
    .actor(Some(passport_id), Some(role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    // Desktop and web clients key off the uppercase frame type. Keeping the
    // ticket in the same shape for WebSocket and SSE avoids two protocol
    // dialects.
    let message = serde_json::json!({
        "type": "TICKET",
        "jti": jti,
        "ticket": ticket,
    })
    .to_string();
    state.ws_hub.publish(&jti.to_string(), message).await;

    Ok(ticket)
}

/// Consume a one-time ticket atomically. Returns the challenge row.
pub async fn consume_ticket(state: &AppState, ticket: &str) -> Result<ChallengeRow, AppError> {
    let ticket_hash = sha256_bytes(ticket.as_bytes()).to_vec();
    let row = sqlx::query_as::<_, ChallengeRow>(
        r#"
        UPDATE login_challenges
        SET state = 'CONSUMED', consumed_at = NOW()
        WHERE ticket_hash = $1
          AND state = 'APPROVED'
          AND expires_at > NOW()
        RETURNING jti, target_client, desktop_fp, match_code, nonce, state, passport_id,
                  expires_at, created_at, approved_at, consumed_at
        "#,
    )
    .bind(&ticket_hash)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        AppError::unauthorized(
            "TICKET_INVALID",
            "login ticket is invalid, expired, or already used",
        )
    })?;

    let event = AuditEvent::new(
        "REMOTE_LOGIN_TICKET_CONSUMED",
        Some(row.jti.to_string()),
        serde_json::json!({"jti": row.jti, "client_type": row.target_client}),
    )
    .actor(row.passport_id, None);
    if let Err(err) = crate::services::audit_chain::append(&state.db, &event).await {
        tracing::error!(error = %err, "failed to append ticket-consumed audit event");
    }

    Ok(row)
}

/// Lazily expire pending challenges. Called from the ops maintenance task.
pub async fn expire_overdue(state: &AppState) -> Result<u64, AppError> {
    let result = sqlx::query(
        "UPDATE login_challenges SET state = 'EXPIRED' WHERE state = 'PENDING' AND expires_at <= NOW()",
    )
    .execute(&state.db)
    .await?;
    Ok(result.rows_affected())
}

/// Used by health/inspection code to show the last audit anchor.
pub fn chain_genesis() -> &'static str {
    GENESIS_HASH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_payload_contains_jti_not_match_code() {
        let row = ChallengeRow {
            jti: Uuid::now_v7(),
            target_client: "DESKTOP".into(),
            desktop_fp: None,
            match_code: "482".into(),
            nonce: vec![1u8; 16],
            state: "PENDING".into(),
            passport_id: None,
            expires_at: Utc::now() + Duration::seconds(60),
            created_at: Utc::now(),
            approved_at: None,
            consumed_at: None,
        };
        let info = ChallengeInfo::from_row(&row, 60);
        let decoded = URL_SAFE_NO_PAD.decode(&info.qr_payload).unwrap();
        let text = String::from_utf8(decoded).unwrap();
        assert!(text.contains("mineraproof-remote-login"));
        assert!(!text.contains("482"));
    }
}
