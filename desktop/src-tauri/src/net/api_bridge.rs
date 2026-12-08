use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiRequest {
    pub method: String,
    pub url: String,
    pub body: Option<serde_json::Value>,
    pub headers: Option<Vec<(String, String)>>,
    pub idempotency_key: Option<String>,
    pub bearer_token: Option<String>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse {
    pub status: u16,
    pub ok: bool,
    pub body_text: String,
    pub json: Option<serde_json::Value>,
}

fn is_allowed_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else { return false; };
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" && scheme != "ws" && scheme != "wss" {
        return false;
    }
    let Some(host) = parsed.host_str() else { return false; };
    host == "127.0.0.1"
        || host == "localhost"
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || host.starts_with("172.16.")
        || host.starts_with("172.17.")
        || host.starts_with("172.18.")
        || host.starts_with("172.19.")
        || host.starts_with("172.2")
        || host.starts_with("172.30.")
        || host.starts_with("172.31.")
        || host == "[::1]"
}

/// Rust-side HTTP bridge. No browser fetch() is used by the UI for backend calls.
#[tauri::command]
pub async fn api_request(req: ApiRequest) -> Result<ApiResponse, String> {
    if !is_allowed_url(&req.url) {
        return Err("URL not allowed by local/private allowlist".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(req.timeout_ms.unwrap_or(15_000)))
        .build()
        .map_err(|e| format!("client build: {e}"))?;

    let method = reqwest::Method::from_bytes(req.method.to_uppercase().as_bytes())
        .map_err(|e| format!("invalid method: {e}"))?;
    let mut builder = client.request(method, &req.url);

    if let Some(token) = &req.bearer_token {
        builder = builder.bearer_auth(token);
    }
    if let Some(headers) = &req.headers {
        for (k, v) in headers {
            builder = builder.header(k, v);
        }
    }
    let idem = req.idempotency_key.unwrap_or_else(|| Uuid::now_v7().to_string());
    builder = builder.header("Idempotency-Key", idem);

    if let Some(body) = &req.body {
        builder = builder.json(body);
    }

    let resp = builder.send().await.map_err(|e| format!("request failed: {e}"))?;
    let status = resp.status().as_u16();
    let ok = resp.status().is_success();
    let body_text = resp.text().await.map_err(|e| format!("read body: {e}"))?;
    let json = serde_json::from_str(&body_text).ok();
    Ok(ApiResponse { status, ok, body_text, json })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsChallengeRequest {
    pub ws_url: String,
    pub desktop_fingerprint: String,
    pub public_key_hex: String,
}

/// Connect to remote-ws for 60s QR challenge. Emits events:
/// - auth://challenge  { jti, matchCode, nonce, expiresAt, qrPayload }
/// - auth://ticket     { ticket }
/// - auth://expired
/// - auth://error      { message }
#[tauri::command]
pub async fn ws_connect_challenge(app: AppHandle, req: WsChallengeRequest) -> Result<(), String> {
    if !is_allowed_url(&req.ws_url) {
        return Err("WS URL not allowed by local/private allowlist".to_string());
    }

    tauri::async_runtime::spawn(async move {
        if let Err(e) = run_ws_challenge(app.clone(), req).await {
            let _ = app.emit("auth://error", serde_json::json!({ "message": e }));
        }
    });
    Ok(())
}

async fn run_ws_challenge(app: AppHandle, req: WsChallengeRequest) -> Result<(), String> {
    let (ws_stream, _) = connect_async(&req.ws_url)
        .await
        .map_err(|e| format!("ws connect: {e}"))?;
    let (mut write, mut read) = ws_stream.split();

    // Initial hello/challenge request payload; server shape may vary, kept explicit.
    let hello = serde_json::json!({
        "type": "HELLO",
        "desktopFingerprint": req.desktop_fingerprint,
        "publicKeyHex": req.public_key_hex,
    });
    write
        .send(Message::Text(hello.to_string().into()))
        .await
        .map_err(|e| format!("ws send: {e}"))?;

    let timeout = tokio::time::sleep(Duration::from_secs(60));
    tokio::pin!(timeout);

    loop {
        tokio::select! {
            _ = &mut timeout => {
                let _ = app.emit("auth://expired", serde_json::json!({}));
                let _ = write.send(Message::Close(None)).await;
                return Ok(());
            }
            msg = read.next() => {
                let Some(msg) = msg else {
                    let _ = app.emit("auth://expired", serde_json::json!({ "reason": "closed" }));
                    return Ok(());
                };
                let msg = msg.map_err(|e| format!("ws read: {e}"))?;
                match msg {
                    Message::Text(txt) => {
                        let parsed: serde_json::Value = serde_json::from_str(&txt).unwrap_or(serde_json::json!({"raw": txt.to_string()}));
                        let msg_type = parsed.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        match msg_type {
                            "CHALLENGE" => { let _ = app.emit("auth://challenge", parsed); }
                            "TICKET" | "APPROVED" => {
                                let _ = app.emit("auth://ticket", parsed);
                                let _ = write.send(Message::Close(None)).await;
                                return Ok(());
                            }
                            "EXPIRED" => {
                                let _ = app.emit("auth://expired", parsed);
                                return Ok(());
                            }
                            "DENIED" => {
                                let _ = app.emit("auth://error", serde_json::json!({"message":"DENIED","detail":parsed}));
                                return Ok(());
                            }
                            _ => {
                                let _ = app.emit("auth://challenge", parsed);
                            }
                        }
                    }
                    Message::Close(_) => {
                        let _ = app.emit("auth://expired", serde_json::json!({ "reason": "close" }));
                        return Ok(());
                    }
                    _ => {}
                }
            }
        }
    }
}
