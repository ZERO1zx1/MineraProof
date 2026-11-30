use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json,
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use chrono::Utc;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use mineraproof_trust_core::{
    Envelope, decrypt_aes256_gcm, encrypt_aes256_gcm, sha256, sha256_hex, verify_domain_signature,
};
use rand::{TryRngCore, rngs::OsRng};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Row, Transaction};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use super::{ApiError, AppState, JwtClaims, UserRole, authorize};

const REMOTE_DOMAIN: &[u8] = b"MineraProof-RemoteAuth-v1:";
const REMOTE_WS_DOMAIN: &[u8] = b"MineraProof-RemoteWS-v1:";

pub(crate) async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &super::ALL_ROLES)?;
    Ok(Json(json!({
        "user_id": auth.user_id,
        "role": auth.role.as_str(),
        "org_id": if auth.org_id.is_empty() { Value::Null } else { Value::String(auth.org_id) },
    })))
}

pub(crate) async fn remote_ws(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| remote_ws_session(socket, state))
}

async fn remote_ws_session(mut socket: WebSocket, state: AppState) {
    let nonce = match random_token(32) {
        Ok(value) => value,
        Err(_) => return,
    };
    if socket
        .send(Message::Text(
            json!({"type":"hello","timeout_ms":60000,"nonce":nonce})
                .to_string()
                .into(),
        ))
        .await
        .is_err()
    {
        return;
    }
    let first = tokio::time::timeout(std::time::Duration::from_secs(15), socket.recv()).await;
    let Some(Ok(Message::Text(text))) = first.ok().flatten() else {
        close_remote_socket(&mut socket, "initial proof required").await;
        return;
    };
    let frame: Value = match serde_json::from_str(text.as_str()) {
        Ok(value) => value,
        Err(_) => {
            close_remote_socket(&mut socket, "invalid init frame").await;
            return;
        }
    };
    let desktop_pubkey = match frame.get("desktop_pubkey").and_then(Value::as_str) {
        Some(value) => value,
        None => {
            close_remote_socket(&mut socket, "desktop key required").await;
            return;
        }
    };
    let nonce_proof = match frame.get("nonce_proof").and_then(Value::as_str) {
        Some(value) => value,
        None => {
            close_remote_socket(&mut socket, "nonce proof required").await;
            return;
        }
    };
    let public_key = match decode_fixed::<32>(desktop_pubkey) {
        Ok(value) => value,
        Err(_) => {
            close_remote_socket(&mut socket, "invalid desktop key").await;
            return;
        }
    };
    let signature = match decode_fixed::<64>(nonce_proof) {
        Ok(value) => value,
        Err(_) => {
            close_remote_socket(&mut socket, "invalid nonce proof").await;
            return;
        }
    };
    if verify_domain_signature(
        &json!({"nonce":nonce}),
        REMOTE_WS_DOMAIN,
        &public_key,
        &signature,
    )
    .is_err()
    {
        close_remote_socket(&mut socket, "nonce proof rejected").await;
        return;
    }
    let Some(pool) = state.pool.as_ref() else {
        close_remote_socket(&mut socket, "database required").await;
        return;
    };
    let jti = Uuid::new_v4();
    let handshake = match random_token(32) {
        Ok(value) => value,
        Err(_) => return,
    };
    let match_code = match random_u32() {
        Ok(value) => format!("{:03}", value % 1000),
        Err(_) => return,
    };
    let fingerprint = URL_SAFE_NO_PAD.encode(sha256(desktop_pubkey.as_bytes()));
    let desktop_os = frame
        .get("desktop_os")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    if sqlx::query(
        r#"insert into public.remote_auth_sessions
           (jti,desktop_fingerprint,desktop_pubkey,match_code,desktop_os,status,expires_at,handshake_hash)
           values ($1,$2,$3,$4,$5,'PENDING',now()+interval '60 seconds',$6)"#,
    )
    .bind(jti)
    .bind(&fingerprint)
    .bind(desktop_pubkey)
    .bind(&match_code)
    .bind(desktop_os)
    .bind(sha256_hex(handshake.as_bytes()))
    .execute(pool)
    .await
    .is_err()
    {
        close_remote_socket(&mut socket, "session creation failed").await;
        return;
    }
    if socket
        .send(Message::Text(
            json!({
                "type":"pending_remote_init",
                "jti":jti,
                "fingerprint":fingerprint,
                "match_code":match_code,
                "handshake_token":handshake,
                "qr_uri":format!("mineraproof://ra/{jti}?h={handshake}&fp={fingerprint}&m={match_code}"),
            })
            .to_string()
            .into(),
        ))
        .await
        .is_err()
    {
        return;
    }
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        if tokio::time::Instant::now() >= deadline {
            let _ = sqlx::query(
                "update public.remote_auth_sessions set status='EXPIRED' where jti=$1 and status='PENDING'",
            )
            .bind(jti)
            .execute(pool)
            .await;
            close_remote_socket(&mut socket, "remote session expired").await;
            return;
        }
        if let Ok(Some((status, Some(bytes)))) = sqlx::query_as::<_, (String, Option<Vec<u8>>)>(
            "select status,ticket_ciphertext from public.remote_auth_sessions where jti=$1",
        )
        .bind(jti)
        .fetch_optional(pool)
        .await
            && status == "APPROVED"
        {
            let Ok(ticket) = decrypt_ticket(&state, jti, &bytes) else {
                return;
            };
            let _ = socket
                .send(Message::Text(
                    json!({"type":"pending_ticket","ticket":ticket,"fingerprint":fingerprint})
                        .to_string()
                        .into(),
                ))
                .await;
            return;
        }
        match tokio::time::timeout(std::time::Duration::from_secs(2), socket.recv()).await {
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) => return,
            _ => {}
        }
    }
}

async fn close_remote_socket(socket: &mut WebSocket, reason: &'static str) {
    let _ = socket
        .send(Message::Close(Some(CloseFrame {
            code: 4003,
            reason: reason.into(),
        })))
        .await;
}

#[derive(Debug, Deserialize)]
pub(crate) struct BootstrapRequest {
    bootstrap_token: String,
    email: String,
    phone_e164: String,
    password: String,
    full_name: String,
}

pub(crate) async fn bootstrap(
    State(state): State<AppState>,
    Json(request): Json<BootstrapRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let pool = require_pool(&state)?;
    let expected = state
        .config
        .bootstrap_token
        .as_deref()
        .ok_or_else(|| ApiError::internal("BOOTSTRAP_TOKEN is not configured"))?;
    if expected
        .as_bytes()
        .ct_eq(request.bootstrap_token.as_bytes())
        .unwrap_u8()
        != 1
    {
        return Err(ApiError::unauthorized("INVALID_BOOTSTRAP_TOKEN"));
    }
    validate_identity(&request.email, &request.phone_e164)?;
    validate_password(&request.password)?;
    let password_phc = hash_password(&state, request.password).await?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    sqlx::query("select pg_advisory_xact_lock(hashtext('bootstrap_first_admin'))")
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    let exists: bool = sqlx::query_scalar(
        "select exists(select 1 from public.user_roles where role='SECURITY_ADMIN')",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    if exists {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "ALREADY_BOOTSTRAPPED",
            Value::Null,
        ));
    }
    let user_id: Uuid = sqlx::query_scalar(
        r#"insert into public.users (email,phone_e164,password_phc,full_name)
           values (lower($1),$2,$3,$4) returning id"#,
    )
    .bind(request.email.trim())
    .bind(request.phone_e164.trim())
    .bind(password_phc)
    .bind(request.full_name.trim())
    .fetch_one(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    sqlx::query(
        "insert into public.user_roles (user_id,role,assigned_by) values ($1,'SECURITY_ADMIN',$1)",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    append_auth_audit(&mut tx, user_id, "FIRST_ADMIN_BOOTSTRAPPED", true).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"user_id":user_id,"role":"SECURITY_ADMIN"})),
    ))
}

#[derive(Debug, Deserialize)]
pub(crate) struct LoginRequest {
    identifier: String,
    password: String,
}

pub(crate) async fn login(
    State(state): State<AppState>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<Value>, ApiError> {
    let pool = require_pool(&state)?;
    let row = sqlx::query(
        r#"
        select u.id, u.org_id, u.password_phc, u.is_active, r.role::text as role
        from public.users u join public.user_roles r on r.user_id=u.id
        where lower(u.email)=lower($1) or u.phone_e164=$1
        limit 1
        "#,
    )
    .bind(request.identifier.trim())
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?;
    let Some(row) = row else {
        burn_password(&state, request.password).await?;
        let _ = append_auth_audit_event(
            pool,
            None,
            "ANONYMOUS",
            "PASSWORD_LOGIN_FAILED",
            &request.identifier,
            false,
        )
        .await;
        return Err(ApiError::unauthorized("INVALID_CREDENTIALS"));
    };
    let active: bool = row.try_get("is_active").map_err(ApiError::internal)?;
    let phc: String = row.try_get("password_phc").map_err(ApiError::internal)?;
    if !active || !verify_password(&state, request.password, phc).await? {
        let user_id: Option<Uuid> = row.try_get("id").ok();
        let role_text: String = row.try_get("role").unwrap_or_else(|_| "UNKNOWN".to_owned());
        let _ = append_auth_audit_event(
            pool,
            user_id,
            &role_text,
            "PASSWORD_LOGIN_FAILED",
            &request.identifier,
            false,
        )
        .await;
        return Err(ApiError::unauthorized("INVALID_CREDENTIALS"));
    }
    let user_id: Uuid = row.try_get("id").map_err(ApiError::internal)?;
    let org_id: Option<Uuid> = row.try_get("org_id").map_err(ApiError::internal)?;
    let role_text: String = row.try_get("role").map_err(ApiError::internal)?;
    let role =
        UserRole::parse(&role_text).ok_or_else(|| ApiError::internal("invalid stored role"))?;
    append_auth_audit_event(
        pool,
        Some(user_id),
        role.as_str(),
        "PASSWORD_LOGIN_SUCCEEDED",
        &request.identifier,
        true,
    )
    .await?;
    issue_tokens(&state, user_id, role, org_id).await.map(Json)
}

#[derive(Debug, Deserialize)]
pub(crate) struct OtpRequest {
    channel: String,
    target: String,
    turnstile_token: String,
}

pub(crate) async fn request_otp(
    State(state): State<AppState>,
    Json(request): Json<OtpRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let pool = require_pool(&state)?;
    if request.turnstile_token.trim().is_empty() {
        return Err(ApiError::bad_request("TURNSTILE_REQUIRED"));
    }
    verify_turnstile(&state, &request.turnstile_token).await?;
    let target = request.target.trim().to_lowercase();
    if request.channel == "SENDSMS_MN" && !is_mn_phone(&target) {
        return Err(ApiError::bad_request("INVALID_MN_PHONE"));
    }
    if request.channel != "SENDSMS_MN" && request.channel != "RESEND_EMAIL" {
        return Err(ApiError::bad_request("INVALID_OTP_CHANNEL"));
    }
    ensure_delivery_config(&state, &request.channel)?;
    let target_hash = sha256_hex(target.as_bytes());
    let cooling_down: bool = sqlx::query_scalar(
        "select exists(select 1 from public.otp_challenges where target_hash=$1 and expires_at > now()+interval '4 minutes')",
    )
    .bind(&target_hash)
    .fetch_one(pool)
    .await
    .map_err(ApiError::internal)?;
    if cooling_down {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "OTP_RESEND_COOLDOWN",
            Value::Null,
        ));
    }
    let recent: i64 = sqlx::query_scalar(
        "select count(*) from public.otp_challenges where target_hash=$1 and expires_at > now() - interval '1 hour'",
    )
    .bind(&target_hash)
    .fetch_one(pool)
    .await
    .map_err(ApiError::internal)?;
    if recent >= 5 {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "OTP_RATE_LIMITED",
            Value::Null,
        ));
    }
    let user_id: Option<Uuid> = sqlx::query_scalar(
        "select id from public.users where lower(email)=lower($1) or phone_e164=$1 limit 1",
    )
    .bind(&target)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?;
    let challenge_id = Uuid::new_v4();
    let code = generate_otp()?;
    let otp_hash = otp_digest(&state, challenge_id, &code)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    sqlx::query(
        r#"insert into public.otp_challenges
           (id,channel,target_hash,otp_hash,expires_at,user_id,delivery_status)
           values ($1,$2,$3,$4,now()+interval '5 minutes',$5,'PENDING')"#,
    )
    .bind(challenge_id)
    .bind(&request.channel)
    .bind(&target_hash)
    .bind(&otp_hash)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;

    if user_id.is_some() {
        deliver_otp(&state, &request.channel, &target, &code).await?;
    }
    sqlx::query("update public.otp_challenges set delivery_status='SENT' where id=$1")
        .bind(challenge_id)
        .execute(pool)
        .await
        .map_err(ApiError::internal)?;
    let mut response = json!({"challenge_id":challenge_id,"expires_in_sec":300});
    if state.config.demo_mode {
        response["dev_code"] = Value::String(code);
    }
    Ok((StatusCode::ACCEPTED, Json(response)))
}

#[derive(Debug, Deserialize)]
pub(crate) struct VerifyOtpRequest {
    challenge_id: Uuid,
    code_6digit: String,
}

pub(crate) async fn verify_otp(
    State(state): State<AppState>,
    Json(request): Json<VerifyOtpRequest>,
) -> Result<Json<Value>, ApiError> {
    let pool = require_pool(&state)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        "select user_id,otp_hash,attempts,expires_at,consumed_at from public.otp_challenges where id=$1 for update",
    )
    .bind(request.challenge_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::unauthorized("INVALID_OTP"))?;
    let attempts: i32 = row.try_get("attempts").map_err(ApiError::internal)?;
    let expires_at: chrono::DateTime<Utc> =
        row.try_get("expires_at").map_err(ApiError::internal)?;
    let consumed_at: Option<chrono::DateTime<Utc>> =
        row.try_get("consumed_at").map_err(ApiError::internal)?;
    if attempts >= 3 {
        return Err(ApiError::new(
            StatusCode::LOCKED,
            "LOCKED_3_ATTEMPTS",
            Value::Null,
        ));
    }
    if consumed_at.is_some() || Utc::now() >= expires_at {
        return Err(ApiError::unauthorized("INVALID_OTP"));
    }
    let expected: String = row.try_get("otp_hash").map_err(ApiError::internal)?;
    let candidate = otp_digest(&state, request.challenge_id, &request.code_6digit)?;
    if expected.as_bytes().ct_eq(candidate.as_bytes()).unwrap_u8() != 1 {
        let new_attempts = attempts + 1;
        sqlx::query("update public.otp_challenges set attempts=$2 where id=$1")
            .bind(request.challenge_id)
            .bind(new_attempts)
            .execute(&mut *tx)
            .await
            .map_err(ApiError::internal)?;
        tx.commit().await.map_err(ApiError::internal)?;
        if new_attempts >= 3 {
            return Err(ApiError::new(
                StatusCode::LOCKED,
                "LOCKED_3_ATTEMPTS",
                Value::Null,
            ));
        }
        return Err(ApiError::unauthorized("INVALID_OTP"));
    }
    let user_id: Option<Uuid> = row.try_get("user_id").map_err(ApiError::internal)?;
    let user_id = user_id.ok_or_else(|| ApiError::unauthorized("INVALID_OTP"))?;
    sqlx::query("update public.otp_challenges set consumed_at=now() where id=$1")
        .bind(request.challenge_id)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    let (role, org_id) = user_role(pool, user_id).await?;
    append_auth_audit_event(
        pool,
        Some(user_id),
        role.as_str(),
        "OTP_LOGIN_SUCCEEDED",
        &request.challenge_id.to_string(),
        true,
    )
    .await?;
    issue_tokens(&state, user_id, role, org_id).await.map(Json)
}

#[derive(Debug, Deserialize)]
pub(crate) struct RefreshRequest {
    refresh_token: String,
}

pub(crate) async fn refresh(
    State(state): State<AppState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<Value>, ApiError> {
    if request.refresh_token.len() < 40 {
        return Err(ApiError::unauthorized("INVALID_REFRESH_TOKEN"));
    }
    let pool = require_pool(&state)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        r#"select user_id,family_id,expires_at,consumed_at,revoked_at
           from public.refresh_tokens where token_hash=$1 for update"#,
    )
    .bind(sha256_hex(request.refresh_token.as_bytes()))
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::unauthorized("INVALID_REFRESH_TOKEN"))?;
    let expires_at: chrono::DateTime<Utc> =
        row.try_get("expires_at").map_err(ApiError::internal)?;
    let consumed_at: Option<chrono::DateTime<Utc>> =
        row.try_get("consumed_at").map_err(ApiError::internal)?;
    let revoked_at: Option<chrono::DateTime<Utc>> =
        row.try_get("revoked_at").map_err(ApiError::internal)?;
    let family_id: Uuid = row.try_get("family_id").map_err(ApiError::internal)?;
    if consumed_at.is_some() && revoked_at.is_none() {
        // Reuse of a rotated token is a session-theft signal. Revoke the whole
        // family, including its newest successor, before failing closed.
        sqlx::query(
            "update public.refresh_tokens set revoked_at=coalesce(revoked_at,now()) where family_id=$1",
        )
        .bind(family_id)
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
        tx.commit().await.map_err(ApiError::internal)?;
        return Err(ApiError::unauthorized("REFRESH_TOKEN_REUSE_DETECTED"));
    }
    if expires_at <= Utc::now() || revoked_at.is_some() {
        return Err(ApiError::unauthorized("INVALID_REFRESH_TOKEN"));
    }
    let user_id: Uuid = row.try_get("user_id").map_err(ApiError::internal)?;
    sqlx::query("update public.refresh_tokens set consumed_at=now() where token_hash=$1")
        .bind(sha256_hex(request.refresh_token.as_bytes()))
        .execute(&mut *tx)
        .await
        .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    let (role, org_id) = user_role(pool, user_id).await?;
    issue_tokens_in_family(&state, user_id, role, org_id, Some(family_id))
        .await
        .map(Json)
}

pub(crate) async fn logout(
    State(state): State<AppState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<Value>, ApiError> {
    if request.refresh_token.len() < 40 {
        return Err(ApiError::unauthorized("INVALID_REFRESH_TOKEN"));
    }
    let pool = require_pool(&state)?;
    let token_hash = sha256_hex(request.refresh_token.as_bytes());
    let family_id: Option<Uuid> =
        sqlx::query_scalar("select family_id from public.refresh_tokens where token_hash=$1")
            .bind(&token_hash)
            .fetch_optional(pool)
            .await
            .map_err(ApiError::internal)?;
    if let Some(family_id) = family_id {
        sqlx::query(
            "update public.refresh_tokens set revoked_at=coalesce(revoked_at,now()) where family_id=$1",
        )
        .bind(family_id)
        .execute(pool)
        .await
        .map_err(ApiError::internal)?;
    }
    // Idempotent and oracle-free: an unknown token produces the same response.
    Ok(Json(json!({"revoked":true})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RemoteInitRequest {
    fingerprint: String,
    desktop_pubkey: String,
    desktop_os: String,
}

pub(crate) async fn remote_init(
    State(state): State<AppState>,
    Json(request): Json<RemoteInitRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let pool = require_pool(&state)?;
    if request.fingerprint.len() != 43 || request.desktop_pubkey.trim().is_empty() {
        return Err(ApiError::bad_request("INVALID_REMOTE_FINGERPRINT"));
    }
    let jti = Uuid::new_v4();
    let handshake = random_token(32)?;
    let match_code = format!("{:03}", random_u32()? % 1000);
    sqlx::query(
        r#"insert into public.remote_auth_sessions
           (jti,desktop_fingerprint,desktop_pubkey,match_code,desktop_os,status,expires_at,handshake_hash)
           values ($1,$2,$3,$4,$5,'PENDING',now()+interval '60 seconds',$6)"#,
    )
    .bind(jti)
    .bind(&request.fingerprint)
    .bind(&request.desktop_pubkey)
    .bind(&match_code)
    .bind(&request.desktop_os)
    .bind(sha256_hex(handshake.as_bytes()))
    .execute(pool)
    .await
    .map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "jti":jti,
            "handshake_token":handshake,
            "match_code":match_code,
            "expires_in_sec":60,
            "qr_uri":format!("mineraproof://ra/{jti}?h={handshake}&fp={}&m={match_code}", request.fingerprint),
        })),
    ))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RemoteFinishRequest {
    jti: Uuid,
    handshake_token: String,
    fingerprint: String,
    device_id: String,
    timestamp: chrono::DateTime<Utc>,
    ed25519_sig: String,
}

pub(crate) async fn remote_finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<RemoteFinishRequest>,
) -> Result<Json<Value>, ApiError> {
    let pool = require_pool(&state)?;
    let auth = authorize(&headers, &state, &super::ALL_ROLES)?;
    let user_id =
        Uuid::parse_str(&auth.user_id).map_err(|_| ApiError::unauthorized("INVALID_SUBJECT"))?;
    if (Utc::now() - request.timestamp)
        .num_seconds()
        .unsigned_abs()
        > 60
    {
        return Err(ApiError::unauthorized("CHALLENGE_EXPIRED"));
    }
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        r#"select desktop_fingerprint,handshake_hash,status,expires_at,consumed_at
           from public.remote_auth_sessions where jti=$1 for update"#,
    )
    .bind(request.jti)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::unauthorized("INVALID_CHALLENGE"))?;
    validate_remote_session(&row, &request.fingerprint, &request.handshake_token)?;
    let device_id = Uuid::parse_str(&request.device_id)
        .map_err(|_| ApiError::bad_request("INVALID_DEVICE_ID"))?;
    let pubkey: Option<String> = sqlx::query_scalar(
        r#"select pubkey_ed25519 from public.user_device_keys
           where user_id=$1 and device_id=$2 and revoked_at is null"#,
    )
    .bind(user_id)
    .bind(device_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    let pubkey = decode_fixed::<32>(
        pubkey
            .as_deref()
            .ok_or_else(|| ApiError::unauthorized("DEVICE_KEY_NOT_REGISTERED"))?,
    )?;
    let signature = decode_fixed::<64>(&request.ed25519_sig)?;
    let signed = json!({
        "jti":request.jti,
        "fingerprint":request.fingerprint,
        "device_id":request.device_id,
        "timestamp":request.timestamp,
    });
    verify_domain_signature(&signed, REMOTE_DOMAIN, &pubkey, &signature)
        .map_err(|_| ApiError::unauthorized("INVALID_DEVICE_SIGNATURE"))?;
    let ticket = random_token(32)?;
    let encrypted_ticket = encrypt_ticket(&state, request.jti, &ticket)?;
    sqlx::query(
        r#"update public.remote_auth_sessions
           set status='APPROVED',approved_user_id=$2,ticket_hash=$3,ticket_ciphertext=$4,mobile_sig=$5
           where jti=$1"#,
    )
    .bind(request.jti)
    .bind(user_id)
    .bind(sha256_hex(ticket.as_bytes()))
    .bind(encrypted_ticket)
    .bind(request.ed25519_sig)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(Json(json!({"status":"APPROVED"})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RemoteStatusQuery {
    handshake_token: String,
}

pub(crate) async fn remote_status(
    State(state): State<AppState>,
    Path(jti): Path<Uuid>,
    Query(query): Query<RemoteStatusQuery>,
) -> Result<Json<Value>, ApiError> {
    let pool = require_pool(&state)?;
    let row = sqlx::query(
        "select handshake_hash,status,expires_at,ticket_ciphertext from public.remote_auth_sessions where jti=$1",
    )
    .bind(jti)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::unauthorized("INVALID_CHALLENGE"))?;
    let expected: Option<String> = row.try_get("handshake_hash").map_err(ApiError::internal)?;
    if !constant_hash_matches(expected.as_deref(), &query.handshake_token) {
        return Err(ApiError::unauthorized("INVALID_CHALLENGE"));
    }
    let expires_at: chrono::DateTime<Utc> =
        row.try_get("expires_at").map_err(ApiError::internal)?;
    if Utc::now() >= expires_at {
        return Err(ApiError::unauthorized("CHALLENGE_EXPIRED"));
    }
    let status: String = row.try_get("status").map_err(ApiError::internal)?;
    if status != "APPROVED" {
        return Ok(Json(json!({"status":status})));
    }
    let encrypted: Option<Vec<u8>> = row
        .try_get("ticket_ciphertext")
        .map_err(ApiError::internal)?;
    let ticket = decrypt_ticket(
        &state,
        jti,
        encrypted
            .as_deref()
            .ok_or_else(|| ApiError::internal("approved ticket missing"))?,
    )?;
    Ok(Json(json!({"status":"APPROVED","ticket":ticket})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RemoteLoginRequest {
    ticket: String,
    fingerprint: String,
}

pub(crate) async fn remote_login(
    State(state): State<AppState>,
    Json(request): Json<RemoteLoginRequest>,
) -> Result<Json<Value>, ApiError> {
    let pool = require_pool(&state)?;
    let mut tx = pool.begin().await.map_err(ApiError::internal)?;
    let row = sqlx::query(
        r#"select jti,approved_user_id,status,expires_at,consumed_at
           from public.remote_auth_sessions
           where ticket_hash=$1 and desktop_fingerprint=$2 for update"#,
    )
    .bind(sha256_hex(request.ticket.as_bytes()))
    .bind(&request.fingerprint)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::unauthorized("INVALID_REMOTE_TICKET"))?;
    let status: String = row.try_get("status").map_err(ApiError::internal)?;
    let expires_at: chrono::DateTime<Utc> =
        row.try_get("expires_at").map_err(ApiError::internal)?;
    let consumed: Option<chrono::DateTime<Utc>> =
        row.try_get("consumed_at").map_err(ApiError::internal)?;
    if consumed.is_some() || status == "CONSUMED" {
        return Err(ApiError::conflict("CHALLENGE_REUSED"));
    }
    if Utc::now() >= expires_at || status != "APPROVED" {
        return Err(ApiError::unauthorized("CHALLENGE_EXPIRED"));
    }
    let jti: Uuid = row.try_get("jti").map_err(ApiError::internal)?;
    let user_id: Uuid = row
        .try_get::<Option<Uuid>, _>("approved_user_id")
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::unauthorized("INVALID_REMOTE_TICKET"))?;
    sqlx::query(
        "update public.remote_auth_sessions set status='CONSUMED',consumed_at=now() where jti=$1",
    )
    .bind(jti)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::internal)?;
    tx.commit().await.map_err(ApiError::internal)?;
    let (role, org_id) = user_role(pool, user_id).await?;
    append_auth_audit_event(
        pool,
        Some(user_id),
        role.as_str(),
        "REMOTE_LOGIN_SUCCEEDED",
        &jti.to_string(),
        true,
    )
    .await?;
    issue_tokens(&state, user_id, role, org_id).await.map(Json)
}

async fn issue_tokens(
    state: &AppState,
    user_id: Uuid,
    role: UserRole,
    org_id: Option<Uuid>,
) -> Result<Value, ApiError> {
    issue_tokens_in_family(state, user_id, role, org_id, None).await
}

async fn issue_tokens_in_family(
    state: &AppState,
    user_id: Uuid,
    role: UserRole,
    org_id: Option<Uuid>,
    family_id: Option<Uuid>,
) -> Result<Value, ApiError> {
    let role_text = role_name(role);
    let org_text = org_id.map(|value| value.to_string()).unwrap_or_default();
    let access_token = if state.config.demo_mode && state.config.jwt_private_key_pem.is_none() {
        format!("demo:{role_text}:{user_id}:{org_text}")
    } else {
        let private_key =
            state.config.jwt_private_key_pem.as_deref().ok_or_else(|| {
                ApiError::internal("JWT_ED25519_PRIVATE_KEY_PEM is not configured")
            })?;
        let now = Utc::now().timestamp() as usize;
        let claims = JwtClaims {
            sub: user_id.to_string(),
            role,
            org_id: org_text.clone(),
            exp: now + 900,
            nbf: now.saturating_sub(5),
            iss: state.config.jwt_issuer.clone(),
            aud: state.config.jwt_audience.clone(),
            typ: "access".to_owned(),
        };
        encode(
            &Header::new(Algorithm::EdDSA),
            &claims,
            &EncodingKey::from_ed_pem(private_key.as_bytes()).map_err(ApiError::internal)?,
        )
        .map_err(ApiError::internal)?
    };
    let refresh_token = random_token(48)?;
    if let Some(pool) = &state.pool {
        sqlx::query(
            "insert into public.refresh_tokens (user_id,token_hash,family_id,expires_at) values ($1,$2,$3,now()+interval '30 days')",
        )
        .bind(user_id)
        .bind(sha256_hex(refresh_token.as_bytes()))
        .bind(family_id.unwrap_or_else(Uuid::new_v4))
        .execute(pool)
        .await
        .map_err(ApiError::internal)?;
    }
    Ok(json!({
        "access_token":access_token,
        "refresh_token":refresh_token,
        "token_type":"Bearer",
        "expires_in_sec":900,
        "user_id":user_id,
        "role":role_text,
        "org_id":org_id,
    }))
}

async fn user_role(
    pool: &sqlx::PgPool,
    user_id: Uuid,
) -> Result<(UserRole, Option<Uuid>), ApiError> {
    let row = sqlx::query(
        "select r.role::text as role,u.org_id from public.users u join public.user_roles r on r.user_id=u.id where u.id=$1 and u.is_active",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| ApiError::unauthorized("ACCOUNT_INACTIVE"))?;
    let role: String = row.try_get("role").map_err(ApiError::internal)?;
    let org_id: Option<Uuid> = row.try_get("org_id").map_err(ApiError::internal)?;
    Ok((
        UserRole::parse(&role).ok_or_else(|| ApiError::internal("invalid stored role"))?,
        org_id,
    ))
}

pub(crate) async fn hash_password(state: &AppState, password: String) -> Result<String, ApiError> {
    let permit = state
        .password_semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(ApiError::internal)
}

async fn verify_password(
    state: &AppState,
    password: String,
    phc: String,
) -> Result<bool, ApiError> {
    let permit = state
        .password_semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        PasswordHash::new(&phc).ok().is_some_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
    .map_err(ApiError::internal)
}

async fn burn_password(state: &AppState, password: String) -> Result<(), ApiError> {
    let _ = hash_password(state, password).await?;
    Ok(())
}

async fn append_auth_audit(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    event: &str,
    sig_valid: bool,
) -> Result<(), ApiError> {
    let payload_hash = sha256_hex(format!("{event}:{user_id}").as_bytes());
    sqlx::query(
        "select public.append_audit_log('security',$1,'SECURITY_ADMIN',$2,null,null,'SYSTEM',$3::char(64),$4)",
    )
    .bind(user_id)
    .bind(event)
    .bind(payload_hash)
    .bind(sig_valid)
    .execute(&mut **tx)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

async fn append_auth_audit_event(
    pool: &sqlx::PgPool,
    user_id: Option<Uuid>,
    role: &str,
    event: &str,
    subject: &str,
    sig_valid: bool,
) -> Result<(), ApiError> {
    let payload_hash = sha256_hex(format!("{event}:{}", subject.trim()).as_bytes());
    sqlx::query(
        "select public.append_audit_log('security',$1,$2,$3,null,null,'SYSTEM',$4::char(64),$5)",
    )
    .bind(user_id)
    .bind(role)
    .bind(event)
    .bind(payload_hash)
    .bind(sig_valid)
    .execute(pool)
    .await
    .map_err(ApiError::internal)?;
    Ok(())
}

async fn deliver_otp(
    state: &AppState,
    channel: &str,
    target: &str,
    code: &str,
) -> Result<(), ApiError> {
    if state.config.demo_mode
        && state.config.resend_api_key.is_none()
        && state.config.sendsms_api_key.is_none()
    {
        return Ok(());
    }
    let client = reqwest::Client::new();
    if channel == "RESEND_EMAIL" {
        let response = client
            .post("https://api.resend.com/emails")
            .bearer_auth(state.config.resend_api_key.as_deref().unwrap_or_default())
            .json(&json!({
                "from":state.config.resend_from.as_deref().unwrap_or("MineraProof <auth@localhost>"),
                "to":[target],
                "subject":"MineraProof verification code",
                "text":format!("Your MineraProof code is {code}. It expires in 5 minutes."),
            }))
            .send()
            .await
            .map_err(ApiError::internal)?;
        if !response.status().is_success() {
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "OTP_DELIVERY_FAILED",
                Value::Null,
            ));
        }
    } else {
        let phone = target.trim_start_matches("+976");
        let response = client
            .post("https://api.sendsms.mn/api/user/send")
            .json(&json!({
                "apiKey":state.config.sendsms_api_key,
                "apiToken":state.config.sendsms_token,
                "phone":phone,
                "message":format!("MineraProof code: {code}"),
                "type":"standard",
            }))
            .send()
            .await
            .map_err(ApiError::internal)?;
        if !response.status().is_success() {
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "OTP_DELIVERY_FAILED",
                Value::Null,
            ));
        }
    }
    Ok(())
}

async fn verify_turnstile(state: &AppState, token: &str) -> Result<(), ApiError> {
    let Some(secret) = state.config.turnstile_secret.as_deref() else {
        if state.config.demo_mode {
            return Ok(());
        }
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "TURNSTILE_NOT_CONFIGURED",
            Value::Null,
        ));
    };
    let response = reqwest::Client::new()
        .post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
        .form(&[("secret", secret), ("response", token)])
        .send()
        .await
        .map_err(ApiError::internal)?;
    let body: Value = response.json().await.map_err(ApiError::internal)?;
    if body.get("success").and_then(Value::as_bool) == Some(true) {
        Ok(())
    } else {
        Err(ApiError::bad_request("TURNSTILE_REJECTED"))
    }
}

fn validate_remote_session(
    row: &sqlx::postgres::PgRow,
    fingerprint: &str,
    handshake: &str,
) -> Result<(), ApiError> {
    let stored_fingerprint: String = row
        .try_get("desktop_fingerprint")
        .map_err(ApiError::internal)?;
    let expected: Option<String> = row.try_get("handshake_hash").map_err(ApiError::internal)?;
    let status: String = row.try_get("status").map_err(ApiError::internal)?;
    let expires_at: chrono::DateTime<Utc> =
        row.try_get("expires_at").map_err(ApiError::internal)?;
    let consumed: Option<chrono::DateTime<Utc>> =
        row.try_get("consumed_at").map_err(ApiError::internal)?;
    if consumed.is_some() || status != "PENDING" {
        return Err(ApiError::conflict("CHALLENGE_REUSED"));
    }
    if Utc::now() >= expires_at {
        return Err(ApiError::unauthorized("CHALLENGE_EXPIRED"));
    }
    if stored_fingerprint != fingerprint || !constant_hash_matches(expected.as_deref(), handshake) {
        return Err(ApiError::unauthorized("INVALID_CHALLENGE"));
    }
    Ok(())
}

fn encrypt_ticket(state: &AppState, jti: Uuid, ticket: &str) -> Result<Vec<u8>, ApiError> {
    let key = state
        .config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let envelope = encrypt_aes256_gcm(ticket.as_bytes(), key, &json!({"remote_jti":jti}))
        .map_err(ApiError::internal)?;
    let mut output = envelope.nonce.to_vec();
    output.extend_from_slice(&envelope.ciphertext);
    Ok(output)
}

fn decrypt_ticket(state: &AppState, jti: Uuid, bytes: &[u8]) -> Result<String, ApiError> {
    if bytes.len() < 13 {
        return Err(ApiError::internal("invalid encrypted ticket"));
    }
    let nonce: [u8; 12] = bytes[..12]
        .try_into()
        .map_err(|_| ApiError::internal("invalid ticket nonce"))?;
    let envelope = Envelope {
        nonce,
        ciphertext: bytes[12..].to_vec(),
    };
    let key = state
        .config
        .kms_kek
        .as_ref()
        .ok_or_else(|| ApiError::internal("KMS_KEK_SECRET is not configured"))?;
    let plaintext = decrypt_aes256_gcm(&envelope, key, &json!({"remote_jti":jti}))
        .map_err(ApiError::internal)?;
    String::from_utf8(plaintext).map_err(ApiError::internal)
}

fn ensure_delivery_config(state: &AppState, channel: &str) -> Result<(), ApiError> {
    if state.config.demo_mode {
        return Ok(());
    }
    let configured = if channel == "RESEND_EMAIL" {
        state.config.resend_api_key.is_some()
    } else {
        state.config.sendsms_api_key.is_some() && state.config.sendsms_token.is_some()
    };
    if configured {
        Ok(())
    } else {
        Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "OTP_PROVIDER_NOT_CONFIGURED",
            Value::Null,
        ))
    }
}

fn otp_digest(state: &AppState, id: Uuid, code: &str) -> Result<String, ApiError> {
    let pepper = state
        .config
        .otp_pepper
        .as_deref()
        .or(if state.config.demo_mode {
            Some("demo-only-pepper")
        } else {
            None
        })
        .ok_or_else(|| ApiError::internal("OTP_PEPPER is not configured"))?;
    Ok(sha256_hex(format!("{pepper}:{id}:{code}").as_bytes()))
}

fn generate_otp() -> Result<String, ApiError> {
    Ok(format!("{:06}", random_u32()? % 1_000_000))
}

fn random_u32() -> Result<u32, ApiError> {
    OsRng.try_next_u32().map_err(ApiError::internal)
}

fn random_token(bytes: usize) -> Result<String, ApiError> {
    let mut buffer = vec![0u8; bytes];
    OsRng
        .try_fill_bytes(&mut buffer)
        .map_err(ApiError::internal)?;
    Ok(URL_SAFE_NO_PAD.encode(buffer))
}

fn constant_hash_matches(expected: Option<&str>, raw: &str) -> bool {
    expected.is_some_and(|value| {
        value
            .as_bytes()
            .ct_eq(sha256_hex(raw.as_bytes()).as_bytes())
            .unwrap_u8()
            == 1
    })
}

fn decode_fixed<const N: usize>(value: &str) -> Result<[u8; N], ApiError> {
    let bytes = hex::decode(value)
        .or_else(|_| STANDARD.decode(value))
        .or_else(|_| URL_SAFE_NO_PAD.decode(value))
        .map_err(|_| ApiError::bad_request("INVALID_CRYPTO_ENCODING"))?;
    bytes
        .try_into()
        .map_err(|_| ApiError::bad_request("INVALID_CRYPTO_LENGTH"))
}

fn validate_identity(email: &str, phone: &str) -> Result<(), ApiError> {
    if !email.contains('@') || !is_mn_phone(phone) {
        return Err(ApiError::bad_request("INVALID_IDENTITY"));
    }
    Ok(())
}

pub(crate) fn validate_password(password: &str) -> Result<(), ApiError> {
    if password.len() < 12 || password.len() > 128 {
        return Err(ApiError::bad_request("WEAK_PASSWORD"));
    }
    Ok(())
}

fn is_mn_phone(phone: &str) -> bool {
    let bytes = phone.as_bytes();
    bytes.len() == 12
        && phone.starts_with("+976")
        && matches!(bytes[4], b'6' | b'8' | b'9')
        && bytes[5..].iter().all(u8::is_ascii_digit)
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
    fn mongolian_phone_validation_is_strict() {
        assert!(is_mn_phone("+97699112233"));
        assert!(!is_mn_phone("+97651112233"));
        assert!(!is_mn_phone("99112233"));
    }

    #[test]
    fn crypto_decoders_accept_hex_and_base64() {
        let bytes = [7u8; 32];
        assert_eq!(decode_fixed::<32>(&hex::encode(bytes)).unwrap(), bytes);
        assert_eq!(decode_fixed::<32>(&STANDARD.encode(bytes)).unwrap(), bytes);
    }
}
