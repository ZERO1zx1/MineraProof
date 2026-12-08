use crate::crypto::ed25519::{sha256_bytes, GENESIS_HASH};
use crate::error::AppError;
use crate::middleware::auth_jwt::issue_access_token;
use crate::middleware::rbac::Role;
use crate::services::audit_chain::{append_in_tx, AuditEvent};
use crate::state::AppState;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Duration, Utc};
use rand::{rngs::OsRng, RngCore};
use serde::Serialize;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub access_expires_at: DateTime<Utc>,
    pub refresh_expires_at: DateTime<Utc>,
    pub session_id: Uuid,
    pub passport_id: Uuid,
    pub org_id: Uuid,
    pub role: String,
    pub full_name: String,
    pub contract_no: String,
    pub client_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub id: Uuid,
    pub client_type: String,
    pub device_label: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub current: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct PassportRow {
    org_id: Uuid,
    role: String,
    full_name: String,
    contract_no: String,
    status: String,
}

#[derive(Debug, sqlx::FromRow)]
struct RefreshRow {
    session_id: Uuid,
    rotated_at: Option<DateTime<Utc>>,
    token_revoked_at: Option<DateTime<Utc>>,
    passport_id: Uuid,
    client_type: String,
    session_expires_at: DateTime<Utc>,
    session_revoked_at: Option<DateTime<Utc>>,
    org_id: Uuid,
    role: String,
    full_name: String,
    contract_no: String,
    passport_status: String,
}

fn new_refresh_token() -> (String, Vec<u8>) {
    let mut raw = [0u8; 32];
    OsRng.fill_bytes(&mut raw);
    let token = URL_SAFE_NO_PAD.encode(raw);
    let hash = sha256_bytes(token.as_bytes()).to_vec();
    (token, hash)
}

fn hash_refresh_token(token: &str) -> Vec<u8> {
    sha256_bytes(token.as_bytes()).to_vec()
}

fn role_of(row_role: &str) -> Result<Role, AppError> {
    Role::parse(row_role)
        .ok_or_else(|| AppError::forbidden("ROLE_UNKNOWN", "passport has an unknown role"))
}

fn validate_client_type(client_type: &str) -> Result<(), AppError> {
    if matches!(client_type, "DESKTOP" | "MOBILE" | "WEB") {
        Ok(())
    } else {
        Err(AppError::bad_request(
            "INVALID_CLIENT_TYPE",
            "client_type must be DESKTOP, MOBILE or WEB",
        ))
    }
}

/// Create a session inside the caller's transaction. Used by mobile binding so
/// the freshly enrolled phone can immediately authenticate for approvals.
pub async fn create_session_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    state: &AppState,
    passport_id: Uuid,
    org_id: Uuid,
    role: Role,
    full_name: &str,
    contract_no: &str,
    client_type: &str,
    device_label: &str,
) -> Result<SessionTokens, AppError> {
    validate_client_type(client_type)?;

    let session_id = Uuid::now_v7();
    let (refresh_token, refresh_hash) = new_refresh_token();
    let now = Utc::now();
    let refresh_expires_at = now + Duration::days(state.cfg.refresh_ttl_days);

    sqlx::query(
        r#"
        INSERT INTO sessions
            (id, passport_id, client_type, device_label, refresh_hash, expires_at, created_at, last_seen_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
        "#,
    )
    .bind(session_id)
    .bind(passport_id)
    .bind(client_type)
    .bind(device_label)
    .bind(&refresh_hash)
    .bind(refresh_expires_at)
    .bind(now)
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        "INSERT INTO refresh_tokens (token_hash, session_id, created_at) VALUES ($1, $2, $3)",
    )
    .bind(&refresh_hash)
    .bind(session_id)
    .bind(now)
    .execute(&mut **tx)
    .await?;

    let (access_token, access_exp) = issue_access_token(
        &state.jwt_encoding,
        &state.cfg,
        passport_id,
        session_id,
        org_id,
        role,
        client_type,
    )?;

    Ok(SessionTokens {
        access_token,
        refresh_token,
        token_type: "Bearer".into(),
        access_expires_at: DateTime::from_timestamp(access_exp, 0).unwrap_or_else(Utc::now),
        refresh_expires_at,
        session_id,
        passport_id,
        org_id,
        role: role.as_str().to_string(),
        full_name: full_name.to_string(),
        contract_no: contract_no.to_string(),
        client_type: client_type.to_string(),
    })
}

/// Create a brand-new session after a successful authentication event.
pub async fn create_session(
    state: &AppState,
    passport_id: Uuid,
    client_type: &str,
    device_label: &str,
) -> Result<SessionTokens, AppError> {
    validate_client_type(client_type)?;

    let passport = sqlx::query_as::<_, PassportRow>(
        "SELECT org_id, role, full_name, contract_no, status FROM passports WHERE id = $1",
    )
    .bind(passport_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("PASSPORT_NOT_FOUND", "passport does not exist"))?;

    if passport.status != "ACTIVE" {
        return Err(AppError::forbidden(
            "PASSPORT_REVOKED",
            "passport is not active",
        ));
    }
    let role = role_of(&passport.role)?;

    let mut tx = state.db.begin().await?;
    let tokens = create_session_in_tx(
        &mut tx,
        state,
        passport_id,
        passport.org_id,
        role,
        &passport.full_name,
        &passport.contract_no,
        client_type,
        device_label,
    )
    .await?;
    tx.commit().await?;
    Ok(tokens)
}

/// Refresh-token rotation. Presenting an already-rotated token is treated as
/// theft: every session for that passport is revoked immediately.
pub async fn rotate_refresh(
    state: &AppState,
    presented_refresh: &str,
) -> Result<SessionTokens, AppError> {
    let presented_hash = hash_refresh_token(presented_refresh);
    let mut tx = state.db.begin().await?;

    let row = sqlx::query_as::<_, RefreshRow>(
        r#"
        SELECT rt.session_id,
               rt.rotated_at,
               rt.revoked_at       AS token_revoked_at,
               s.passport_id,
               s.client_type,
               s.expires_at        AS session_expires_at,
               s.revoked_at        AS session_revoked_at,
               p.org_id,
               p.role,
               p.full_name,
               p.contract_no,
               p.status            AS passport_status
        FROM refresh_tokens rt
        JOIN sessions s ON s.id = rt.session_id
        JOIN passports p ON p.id = s.passport_id
        WHERE rt.token_hash = $1
        FOR UPDATE OF rt, s
        "#,
    )
    .bind(&presented_hash)
    .fetch_optional(&mut *tx)
    .await?;

    let row = match row {
        Some(row) => row,
        None => {
            tx.rollback().await?;
            return Err(AppError::unauthorized(
                "INVALID_REFRESH_TOKEN",
                "refresh token is invalid",
            ));
        }
    };

    let reuse = row.rotated_at.is_some() || row.token_revoked_at.is_some();
    if reuse {
        // Security escalation: burn every active session and token for this
        // passport, then record the event before returning 401.
        sqlx::query(
            "UPDATE sessions SET revoked_at = NOW() WHERE passport_id = $1 AND revoked_at IS NULL",
        )
        .bind(row.passport_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            r#"
            UPDATE refresh_tokens rt
            SET revoked_at = NOW()
            FROM sessions s
            WHERE rt.session_id = s.id AND s.passport_id = $1 AND rt.revoked_at IS NULL
            "#,
        )
        .bind(row.passport_id)
        .execute(&mut *tx)
        .await?;

        let event = AuditEvent::new(
            "REFRESH_REUSE_DETECTED",
            Some(row.session_id.to_string()),
            serde_json::json!({
                "session_id": row.session_id,
                "client_type": row.client_type,
                "action": "ALL_SESSIONS_REVOKED",
            }),
        )
        .actor(Some(row.passport_id), Some(&row.role));
        append_in_tx(&mut tx, &event).await?;
        tx.commit().await?;

        return Err(AppError::unauthorized(
            "REFRESH_REUSE_DETECTED",
            "refresh token reuse detected; all sessions for this passport were revoked",
        ));
    }

    let now = Utc::now();
    if row.session_revoked_at.is_some()
        || row.session_expires_at <= now
        || row.passport_status != "ACTIVE"
    {
        tx.rollback().await?;
        return Err(AppError::unauthorized(
            "SESSION_REVOKED",
            "session has been revoked or has expired",
        ));
    }

    let role = role_of(&row.role)?;
    let (new_refresh, new_hash) = new_refresh_token();
    let new_expiry = now + Duration::days(state.cfg.refresh_ttl_days);

    sqlx::query("UPDATE refresh_tokens SET rotated_at = $2 WHERE token_hash = $1")
        .bind(&presented_hash)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        r#"
        INSERT INTO refresh_tokens (token_hash, session_id, created_at)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(&new_hash)
    .bind(row.session_id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        r#"
        UPDATE sessions
        SET refresh_hash = $2, expires_at = $3, last_seen_at = $4
        WHERE id = $1
        "#,
    )
    .bind(row.session_id)
    .bind(&new_hash)
    .bind(new_expiry)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    let event = AuditEvent::new(
        "REFRESH_ROTATED",
        Some(row.session_id.to_string()),
        serde_json::json!({
            "session_id": row.session_id,
            "client_type": row.client_type,
        }),
    )
    .actor(Some(row.passport_id), Some(&row.role));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    let (access_token, access_exp) = issue_access_token(
        &state.jwt_encoding,
        &state.cfg,
        row.passport_id,
        row.session_id,
        row.org_id,
        role,
        &row.client_type,
    )?;

    Ok(SessionTokens {
        access_token,
        refresh_token: new_refresh,
        token_type: "Bearer".into(),
        access_expires_at: DateTime::from_timestamp(access_exp, 0).unwrap_or_else(Utc::now),
        refresh_expires_at: new_expiry,
        session_id: row.session_id,
        passport_id: row.passport_id,
        org_id: row.org_id,
        role: role.as_str().to_string(),
        full_name: row.full_name,
        contract_no: row.contract_no,
        client_type: row.client_type,
    })
}

pub async fn list_sessions(
    state: &AppState,
    passport_id: Uuid,
    current_session_id: Uuid,
) -> Result<Vec<SessionView>, AppError> {
    let rows: Vec<(
        Uuid,
        String,
        String,
        DateTime<Utc>,
        DateTime<Utc>,
        DateTime<Utc>,
        Option<DateTime<Utc>>,
    )> = sqlx::query_as(
        r#"
        SELECT id, client_type, device_label, created_at, last_seen_at, expires_at, revoked_at
        FROM sessions
        WHERE passport_id = $1
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(passport_id)
    .fetch_all(&state.db)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(id, client_type, device_label, created_at, last_seen_at, expires_at, revoked_at)| {
                SessionView {
                    id,
                    client_type,
                    device_label,
                    created_at,
                    last_seen_at,
                    expires_at,
                    revoked_at,
                    current: id == current_session_id,
                }
            },
        )
        .collect())
}

pub async fn revoke_session(
    state: &AppState,
    passport_id: Uuid,
    actor_role: Role,
    session_id: Uuid,
) -> Result<(), AppError> {
    let mut tx = state.db.begin().await?;
    let row: Option<(Uuid, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        r#"
        SELECT id, client_type, revoked_at
        FROM sessions
        WHERE id = $1 AND passport_id = $2
        FOR UPDATE
        "#,
    )
    .bind(session_id)
    .bind(passport_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (id, client_type, revoked_at) = row.ok_or_else(|| {
        AppError::not_found(
            "SESSION_NOT_FOUND",
            "session does not belong to this passport",
        )
    })?;
    if revoked_at.is_some() {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "SESSION_ALREADY_REVOKED",
            "session is already revoked",
        ));
    }

    sqlx::query("UPDATE sessions SET revoked_at = NOW() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = NOW() WHERE session_id = $1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let event = AuditEvent::new(
        "SESSION_REVOKED",
        Some(id.to_string()),
        serde_json::json!({"session_id": id, "client_type": client_type}),
    )
    .actor(Some(passport_id), Some(actor_role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;
    Ok(())
}

/// Used by the audit verifier and health endpoint when no chain exists yet.
pub fn empty_head() -> (i64, String) {
    (0, GENESIS_HASH.to_string())
}

/// Mark all sessions for a passport revoked (admin/security action).
pub async fn revoke_all_sessions(
    tx: &mut PgConnection,
    passport_id: Uuid,
) -> Result<u64, AppError> {
    let result = sqlx::query(
        "UPDATE sessions SET revoked_at = NOW() WHERE passport_id = $1 AND revoked_at IS NULL",
    )
    .bind(passport_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        r#"
        UPDATE refresh_tokens rt
        SET revoked_at = NOW()
        FROM sessions s
        WHERE rt.session_id = s.id AND s.passport_id = $1 AND rt.revoked_at IS NULL
        "#,
    )
    .bind(passport_id)
    .execute(&mut *tx)
    .await?;
    Ok(result.rows_affected())
}
