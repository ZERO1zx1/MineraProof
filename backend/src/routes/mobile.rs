use crate::crypto::cose_passport::{issue_passport, PassportClaims};
use crate::crypto::ed25519::{decode_key_hex_or_b64, sha256_bytes};
use crate::crypto::kms_envelope;
use crate::crypto::ntag424_cmac::decode_uid;
use crate::error::AppError;
use crate::middleware::auth_jwt::AuthUser;
use crate::middleware::rate_limit;
use crate::middleware::rbac::{require_roles, Role};
use crate::services::audit_chain::{append_in_tx, AuditEvent};
use crate::services::auth_broker::approve;
use crate::services::nfc_service;
use crate::services::session_service::create_session_in_tx;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use uuid::Uuid;

pub fn router(rate_limit_enabled: bool) -> Router<AppState> {
    let bind = Router::new()
        .route("/mobile/bind", post(bind))
        .route("/mobile/invites", post(create_invite))
        .layer(rate_limit::policy(5, rate_limit_enabled));
    let verify = Router::new()
        .route("/mobile/nfc/verify", post(nfc_verify))
        .layer(rate_limit::policy(30, rate_limit_enabled));
    let approve_route = Router::new()
        .route("/mobile/auth/approve", post(auth_approve))
        .layer(rate_limit::policy(10, rate_limit_enabled));
    let stream = Router::new().route("/mobile/auth/stream", get(auth_stream));

    bind.merge(verify).merge(approve_route).merge(stream)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BindRequest {
    invite_token: String,
    device_pubkey: String,
    #[serde(default)]
    nfc_uid: Option<String>,
    #[serde(default)]
    ksdm: Option<String>,
    #[serde(default)]
    k_sdm: Option<String>,
    #[serde(default)]
    device_label: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct InviteRow {
    invite_id: Uuid,
    passport_id: Uuid,
    org_id: Uuid,
    expires_at: chrono::DateTime<Utc>,
    used_at: Option<chrono::DateTime<Utc>>,
    passport_status: String,
    role: String,
    full_name: String,
    contract_no: String,
    existing_device_pubkey: Option<Vec<u8>>,
}

async fn bind(
    State(state): State<AppState>,
    Json(request): Json<BindRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    if request.invite_token.trim().is_empty() {
        return Err(AppError::bad_request(
            "INVITE_REQUIRED",
            "inviteToken is required",
        ));
    }

    let device_pubkey = decode_key_hex_or_b64(&request.device_pubkey)?;
    if device_pubkey.len() != 32 {
        return Err(AppError::bad_request(
            "INVALID_DEVICE_PUBKEY",
            "device public key must be exactly 32 bytes",
        ));
    }
    let nfc_uid = request.nfc_uid.as_deref().map(decode_uid).transpose()?;
    let k_sdm_raw = request.ksdm.as_deref().or(request.k_sdm.as_deref());
    let k_sdm = k_sdm_raw
        .map(decode_key_hex_or_b64)
        .transpose()?
        .filter(|key| !key.is_empty());
    if let Some(key) = &k_sdm {
        if key.len() != 16 {
            return Err(AppError::bad_request(
                "INVALID_K_SDM",
                "K_sdm must be exactly 16 bytes",
            ));
        }
    }

    let token_hash = sha256_bytes(request.invite_token.trim().as_bytes()).to_vec();
    let mut tx = state.db.begin().await?;

    let invite = sqlx::query_as::<_, InviteRow>(
        r#"
        SELECT i.id AS invite_id,
               i.passport_id,
               i.org_id,
               i.expires_at,
               i.used_at,
               p.status AS passport_status,
               p.role,
               p.full_name,
               p.contract_no,
               p.device_pubkey AS existing_device_pubkey
        FROM invite_tokens i
        JOIN passports p ON p.id = i.passport_id
        WHERE i.token_hash = $1
        FOR UPDATE OF i
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::unauthorized("INVITE_INVALID", "invite token is invalid"))?;

    if invite.used_at.is_some() {
        tx.rollback().await?;
        return Err(AppError::unauthorized(
            "INVITE_ALREADY_USED",
            "invite token has already been used",
        ));
    }
    if invite.expires_at <= Utc::now() {
        tx.rollback().await?;
        return Err(AppError::unauthorized(
            "INVITE_EXPIRED",
            "invite token has expired",
        ));
    }
    if invite.passport_status != "ACTIVE" {
        tx.rollback().await?;
        return Err(AppError::forbidden(
            "PASSPORT_REVOKED",
            "passport is not active",
        ));
    }
    if invite.existing_device_pubkey.is_some() {
        tx.rollback().await?;
        return Err(AppError::conflict(
            "DEVICE_ALREADY_BOUND",
            "this passport already has a bound device key; revoke it before rebinding",
        ));
    }

    let role = Role::parse(&invite.role)
        .ok_or_else(|| AppError::forbidden("ROLE_UNKNOWN", "passport has an unknown role"))?;
    let device_label = request
        .device_label
        .clone()
        .unwrap_or_else(|| "Mobile 3D Passport".to_string());

    let update = sqlx::query(
        r#"
        UPDATE passports
        SET device_pubkey = $2,
            nfc_uid = COALESCE($3, nfc_uid),
            updated_at = NOW()
        WHERE id = $1 AND status = 'ACTIVE' AND device_pubkey IS NULL
        "#,
    )
    .bind(invite.passport_id)
    .bind(&device_pubkey)
    .bind(&nfc_uid)
    .execute(&mut *tx)
    .await;

    if let Err(err) = update {
        tx.rollback().await?;
        return Err(match &err {
            sqlx::Error::Database(db) if db.is_unique_violation() => AppError::conflict(
                "DEVICE_OR_NFC_ALREADY_BOUND",
                "device key or NFC UID is already bound to another passport",
            ),
            _ => AppError::Sqlx(err),
        });
    }

    if let Some(key) = &k_sdm {
        let wrapped = kms_envelope::wrap(
            &state.cfg.kms_kek_secret,
            key,
            &nfc_service::passport_key_aad(invite.passport_id),
        )?;
        sqlx::query(
            r#"
            INSERT INTO nfc_keys (passport_id, k_sdm_enc, nonce, key_version)
            VALUES ($1, $2, $3, 1)
            ON CONFLICT (passport_id) DO UPDATE
            SET k_sdm_enc = EXCLUDED.k_sdm_enc,
                nonce = EXCLUDED.nonce,
                key_version = nfc_keys.key_version + 1
            "#,
        )
        .bind(invite.passport_id)
        .bind(&wrapped.ciphertext)
        .bind(&wrapped.nonce)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("UPDATE invite_tokens SET used_at = NOW() WHERE id = $1")
        .bind(invite.invite_id)
        .execute(&mut *tx)
        .await?;

    let event = AuditEvent::new(
        "MOBILE_DEVICE_BOUND",
        Some(invite.passport_id.to_string()),
        serde_json::json!({
            "passport_id": invite.passport_id,
            "org_id": invite.org_id,
            "device_label": device_label,
            "nfc_uid_enrolled": nfc_uid.is_some(),
            "nfc_key_provisioned": k_sdm.is_some(),
        }),
    )
    .actor(Some(invite.passport_id), Some(&invite.role));
    append_in_tx(&mut tx, &event).await?;

    // Issue the first MOBILE session in the same transaction as the binding.
    // This is what lets the freshly enrolled phone call /mobile/auth/approve.
    let tokens = create_session_in_tx(
        &mut tx,
        &state,
        invite.passport_id,
        invite.org_id,
        role,
        &invite.full_name,
        &invite.contract_no,
        "MOBILE",
        &device_label,
    )
    .await?;
    tx.commit().await?;

    let passport = issue_passport(
        &state.passport_signing,
        &PassportClaims {
            passport_id: invite.passport_id,
            org_id: invite.org_id,
            role,
            device_pubkey: device_pubkey
                .as_slice()
                .try_into()
                .map_err(|_| AppError::bad_request("INVALID_DEVICE_PUBKEY", "bad key length"))?,
            issued_at: Utc::now().timestamp(),
        },
    )?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "passportId": invite.passport_id,
        "orgId": invite.org_id,
        "role": invite.role,
        "fullName": invite.full_name,
        "cosePassportB64": base64::engine::general_purpose::STANDARD.encode(passport),
        "issuedAt": Utc::now(),
        "session": tokens,
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateInviteRequest {
    passport_id: Uuid,
    #[serde(default)]
    ttl_seconds: Option<i64>,
}

async fn create_invite(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<CreateInviteRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_roles(user.role, &[Role::Admin, Role::SecurityAdmin])?;

    let ttl = request.ttl_seconds.unwrap_or(900).clamp(60, 86_400);
    let row: Option<(Uuid, Uuid, String)> =
        sqlx::query_as("SELECT id, org_id, status FROM passports WHERE id = $1")
            .bind(request.passport_id)
            .fetch_optional(&state.db)
            .await?;
    let (_, org_id, status) =
        row.ok_or_else(|| AppError::not_found("PASSPORT_NOT_FOUND", "passport does not exist"))?;
    if status != "ACTIVE" {
        return Err(AppError::forbidden(
            "PASSPORT_REVOKED",
            "passport is not active",
        ));
    }
    if org_id != user.org_id {
        return Err(AppError::forbidden(
            "ORG_MISMATCH",
            "passport belongs to a different organization",
        ));
    }

    let mut raw = [0u8; 32];
    OsRng.fill_bytes(&mut raw);
    let token = URL_SAFE_NO_PAD.encode(raw);
    let token_hash = sha256_bytes(token.as_bytes()).to_vec();
    let invite_id = Uuid::now_v7();
    let expires_at = Utc::now() + Duration::seconds(ttl);

    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO invite_tokens (id, org_id, passport_id, token_hash, expires_at, created_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(invite_id)
    .bind(org_id)
    .bind(request.passport_id)
    .bind(&token_hash)
    .bind(expires_at)
    .bind(user.passport_id)
    .execute(&mut *tx)
    .await?;

    let event = AuditEvent::new(
        "MOBILE_INVITE_CREATED",
        Some(request.passport_id.to_string()),
        serde_json::json!({
            "invite_id": invite_id,
            "passport_id": request.passport_id,
            "expires_at": expires_at,
        }),
    )
    .actor(Some(user.passport_id), Some(user.role.as_str()));
    append_in_tx(&mut tx, &event).await?;
    tx.commit().await?;

    Ok(Json(serde_json::json!({
        "inviteId": invite_id,
        "passportId": request.passport_id,
        "inviteToken": token,
        "expiresAt": expires_at,
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NfcVerifyRequest {
    uid: String,
    ctr: u32,
    cmac: String,
}

async fn nfc_verify(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<NfcVerifyRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let uid = decode_uid(&request.uid)?;
    nfc_service::verify_for_passport(&state, user.passport_id, &uid, request.ctr, &request.cmac)
        .await?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "verified": true,
        "passportId": user.passport_id,
        "ctr": request.ctr,
        "verifiedAt": Utc::now(),
    })))
}

async fn auth_stream(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    if !user.is_mobile() {
        return Err(AppError::forbidden(
            "MOBILE_ONLY",
            "the mobile auth stream is only available to MOBILE sessions",
        ));
    }
    Ok(ws.on_upgrade(move |socket| handle_auth_stream(socket, state)))
}

async fn handle_auth_stream(mut socket: WebSocket, state: AppState) {
    let mut receiver = state.ws_hub.subscribe("mobile").await;
    if socket
        .send(Message::Text("{\"type\":\"READY\"}".into()))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            message = receiver.recv() => {
                match message {
                    Ok(text) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApproveRequest {
    jti: Uuid,
    match_code: String,
    signature: String,
}

async fn auth_approve(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<ApproveRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let ticket = approve(
        &state,
        user.passport_id,
        user.role,
        request.jti,
        &request.match_code,
        &request.signature,
    )
    .await?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "jti": request.jti,
        "ticket": ticket,
    })))
}
