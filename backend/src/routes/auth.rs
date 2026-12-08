use crate::error::AppError;
use crate::middleware::auth_jwt::AuthUser;
use crate::middleware::rate_limit;
use crate::services::auth_broker::{consume_ticket, create_challenge};
use crate::services::nfc_service;
use crate::services::session_service::{
    create_session, list_sessions, revoke_session, rotate_refresh, SessionTokens,
};
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures_util::stream::{self, Stream, StreamExt};
use serde::Deserialize;
use std::convert::Infallible;
use std::time::Duration;
use uuid::Uuid;

pub fn router(rate_limit_enabled: bool) -> Router<AppState> {
    let challenge = Router::new()
        .route("/auth/remote-ws", get(remote_ws))
        .route("/auth/remote-sse", get(remote_sse))
        .route("/auth/nfc-login", post(nfc_login))
        .layer(rate_limit::policy(20, rate_limit_enabled));
    let ticket_exchange = Router::new()
        .route("/auth/remote-login", post(remote_login))
        .layer(rate_limit::policy(10, rate_limit_enabled));
    let refresh = Router::new()
        .route("/auth/refresh", post(refresh))
        .layer(rate_limit::policy(30, rate_limit_enabled));
    let sessions = Router::new()
        .route("/sessions", get(get_sessions))
        .route("/sessions/{id}", delete(delete_session));

    challenge
        .merge(ticket_exchange)
        .merge(refresh)
        .merge(sessions)
}

async fn remote_ws(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_remote_ws(socket, state))
}

async fn handle_remote_ws(mut socket: WebSocket, state: AppState) {
    let mut desktop_fp = None;
    let mut target_client = "DESKTOP".to_string();

    // Optional HELLO frame: {"type":"HELLO","desktopFingerprint":"...","targetClient":"DESKTOP"}
    let hello = tokio::time::timeout(std::time::Duration::from_secs(5), socket.recv()).await;
    if let Ok(Some(Ok(Message::Text(text)))) = hello {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            desktop_fp = value
                .get("desktopFingerprint")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);
            if let Some(client) = value.get("targetClient").and_then(|v| v.as_str()) {
                if matches!(client, "DESKTOP" | "WEB") {
                    target_client = client.to_string();
                }
            }
        }
    }

    let challenge = match create_challenge(&state, &target_client, desktop_fp).await {
        Ok(challenge) => challenge,
        Err(err) => {
            let payload = serde_json::json!({"type": "ERROR", "code": err.code(), "message": err.to_string()});
            let _ = socket.send(Message::Text(payload.to_string().into())).await;
            return;
        }
    };

    let frame = serde_json::json!({
        "type": "CHALLENGE",
        "jti": challenge.jti,
        "targetClient": challenge.target_client,
        "matchCode": challenge.match_code,
        "nonce": challenge.nonce_b64,
        "qrPayload": challenge.qr_payload,
        "expiresAt": challenge.expires_at,
        "ttlSeconds": challenge.ttl_seconds,
    });
    if socket
        .send(Message::Text(frame.to_string().into()))
        .await
        .is_err()
    {
        return;
    }

    let mut receiver = state.ws_hub.subscribe(&challenge.jti.to_string()).await;
    let expiry = tokio::time::sleep(std::time::Duration::from_secs(
        state.cfg.challenge_ttl_secs.max(1) as u64,
    ));
    tokio::pin!(expiry);

    loop {
        tokio::select! {
            _ = &mut expiry => {
                let _ = sqlx::query(
                    "UPDATE login_challenges SET state = 'EXPIRED' WHERE jti = $1 AND state = 'PENDING'",
                )
                .bind(challenge.jti)
                .execute(&state.db)
                .await;
                let _ = socket
                    .send(Message::Text("{\"type\":\"EXPIRED\"}".into()))
                    .await;
                break;
            }
            message = receiver.recv() => {
                match message {
                    Ok(text) => {
                        let _ = socket.send(Message::Text(text.into())).await;
                        break;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = socket.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    state.ws_hub.remove(&challenge.jti.to_string()).await;
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteSseQuery {
    #[serde(default)]
    target_client: Option<String>,
    #[serde(default)]
    desktop_fingerprint: Option<String>,
}

/// HTTP fallback for networks where WebSocket upgrades are blocked. The
/// challenge is created on connect; the one-time ticket arrives as a named
/// `ticket` SSE event.
async fn remote_sse(
    State(state): State<AppState>,
    Query(query): Query<RemoteSseQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let target_client = query.target_client.as_deref().unwrap_or("WEB");
    let challenge = create_challenge(&state, target_client, query.desktop_fingerprint).await?;
    let receiver = state.ws_hub.subscribe(&challenge.jti.to_string()).await;

    let frame = serde_json::json!({
        "type": "CHALLENGE",
        "jti": challenge.jti,
        "targetClient": challenge.target_client,
        "matchCode": challenge.match_code,
        "nonce": challenge.nonce_b64,
        "qrPayload": challenge.qr_payload,
        "expiresAt": challenge.expires_at,
        "ttlSeconds": challenge.ttl_seconds,
    })
    .to_string();

    let first = stream::once(async move { Ok(Event::default().event("challenge").data(frame)) });

    let jti = challenge.jti;
    let deadline = tokio::time::Instant::now()
        + Duration::from_secs(state.cfg.challenge_ttl_secs.max(1) as u64);
    let stream_state = state.clone();
    let rest = stream::unfold(
        Some((receiver, deadline, jti, stream_state)),
        |state| async move {
            let (mut receiver, deadline, jti, state) = state?;
            tokio::select! {
                _ = tokio::time::sleep_until(deadline) => {
                    let _ = sqlx::query(
                        "UPDATE login_challenges SET state = 'EXPIRED' WHERE jti = $1 AND state = 'PENDING'",
                    )
                    .bind(jti)
                    .execute(&state.db)
                    .await;
                    state.ws_hub.remove(&jti.to_string()).await;
                    Some((
                        Ok(Event::default().event("expired").data("{\"type\":\"EXPIRED\"}")),
                        None,
                    ))
                }
                message = receiver.recv() => {
                    match message {
                        Ok(text) => {
                            state.ws_hub.remove(&jti.to_string()).await;
                            Some((Ok(Event::default().event("ticket").data(text)), None))
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                            Some((
                                Ok(Event::default().comment("event stream lagged; still listening")),
                                Some((receiver, deadline, jti, state)),
                            ))
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                            state.ws_hub.remove(&jti.to_string()).await;
                            None
                        }
                    }
                }
            }
        },
    );

    Ok(Sse::new(first.chain(rest)).keep_alive(KeepAlive::default()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteLoginRequest {
    ticket: String,
    #[serde(default)]
    desktop_fingerprint: Option<String>,
    #[serde(default)]
    device_label: Option<String>,
}

async fn remote_login(
    State(state): State<AppState>,
    Json(request): Json<RemoteLoginRequest>,
) -> Result<Json<SessionTokens>, AppError> {
    if request.ticket.trim().is_empty() {
        return Err(AppError::bad_request(
            "TICKET_REQUIRED",
            "ticket is required",
        ));
    }
    let challenge = consume_ticket(&state, &request.ticket).await?;
    let passport_id = challenge.passport_id.ok_or_else(|| {
        AppError::unauthorized("TICKET_INVALID", "ticket is not bound to a passport")
    })?;
    let label = request
        .device_label
        .or(request.desktop_fingerprint)
        .unwrap_or_else(|| format!("{} remote login", challenge.target_client));

    let tokens = create_session(&state, passport_id, &challenge.target_client, &label).await?;
    Ok(Json(tokens))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NfcLoginRequest {
    uid: String,
    ctr: u32,
    cmac: String,
    #[serde(default)]
    device_label: Option<String>,
}

async fn nfc_login(
    State(state): State<AppState>,
    Json(request): Json<NfcLoginRequest>,
) -> Result<Json<SessionTokens>, AppError> {
    let uid = crate::crypto::ntag424_cmac::decode_uid(&request.uid)?;
    let passport_id = nfc_service::verify_by_uid(&state, &uid, request.ctr, &request.cmac).await?;
    let label = request
        .device_label
        .unwrap_or_else(|| "USB NFC reader".to_string());
    let tokens = create_session(&state, passport_id, "DESKTOP", &label).await?;
    Ok(Json(tokens))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefreshRequest {
    refresh_token: String,
}

async fn refresh(
    State(state): State<AppState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<SessionTokens>, AppError> {
    let tokens = rotate_refresh(&state, &request.refresh_token).await?;
    Ok(Json(tokens))
}

async fn get_sessions(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<serde_json::Value>, AppError> {
    let sessions = list_sessions(&state, user.passport_id, user.session_id).await?;
    Ok(Json(serde_json::json!({ "sessions": sessions })))
}

async fn delete_session(
    State(state): State<AppState>,
    user: AuthUser,
    Path(session_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    revoke_session(&state, user.passport_id, user.role, session_id).await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "sessionId": session_id,
        "revoked": true,
    })))
}
