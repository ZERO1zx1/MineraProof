use crate::error::AppError;
use crate::middleware::auth_jwt::AuthUser;
use crate::middleware::rbac::{require_roles, Role};
use crate::services::audit_chain::{self, ChainVerification};
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use serde::Deserialize;
use std::sync::OnceLock;

static METRICS_HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();

/// Install the global Prometheus recorder exactly once. Returns `None` when
/// metrics are disabled or a recorder is already installed by an embedding
/// application.
pub fn install_metrics() -> Option<PrometheusHandle> {
    if let Some(handle) = METRICS_HANDLE.get() {
        return Some(handle.clone());
    }
    match PrometheusBuilder::new().install_recorder() {
        Ok(handle) => {
            let _ = METRICS_HANDLE.set(handle.clone());
            Some(handle)
        }
        Err(err) => {
            tracing::warn!(error = %err, "Prometheus recorder was not installed");
            None
        }
    }
}

pub fn router(_rate_limit_enabled: bool) -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/audit/verify", get(audit_verify))
        .route("/audit/logs", get(audit_logs))
}

/// Loopback-only Prometheus surface, served on `METRICS_ADDR` (default
/// `127.0.0.1:9101`) instead of the LAN API socket.
pub fn metrics_router() -> Router {
    Router::new().route("/metrics", get(metrics))
}

async fn health(State(state): State<AppState>) -> Response {
    let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();
    let head = audit_chain::head(&state.db, audit_chain::DEFAULT_CHAIN_ID)
        .await
        .ok()
        .flatten();
    let kms_ok = crate::crypto::kms_envelope::self_test(&state.cfg.kms_kek_secret);
    let now = chrono::Utc::now();

    let body = Json(serde_json::json!({
        "status": if db_ok && kms_ok { "ok" } else { "degraded" },
        "server_utc": now,
        "started_at": state.started_at,
        "uptime_seconds": (now - state.started_at).num_seconds(),
        "version": env!("CARGO_PKG_VERSION"),
        "database": if db_ok { "up" } else { "down" },
        "kms_self_test": if kms_ok { "ok" } else { "failed" },
        "audit": {
            "chain_id": audit_chain::DEFAULT_CHAIN_ID,
            "seq": head.as_ref().map(|(seq, _)| *seq),
            "curr_hash": head.as_ref().map(|(_, hash)| hash.clone()),
        },
        "tls": if state.cfg.tls_cert_path.is_some() { "tls13" } else { "local-http" },
    }));

    if db_ok && kms_ok {
        (StatusCode::OK, body).into_response()
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, body).into_response()
    }
}

#[derive(Debug, Deserialize)]
struct AuditQuery {
    #[serde(default, alias = "chainId")]
    chain_id: Option<String>,
}

async fn audit_verify(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<AuditQuery>,
) -> Result<Json<ChainVerification>, AppError> {
    require_roles(user.role, &[Role::SecurityAdmin, Role::Admin])?;
    let chain_id = query
        .chain_id
        .unwrap_or_else(|| audit_chain::DEFAULT_CHAIN_ID.to_string());
    let verification = audit_chain::verify_chain(&state.db, &chain_id).await?;
    Ok(Json(verification))
}

#[derive(Debug, Deserialize)]
struct AuditLogsQuery {
    #[serde(default, alias = "chainId")]
    chain_id: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    offset: Option<i64>,
}

async fn audit_logs(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<AuditLogsQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_roles(user.role, &[Role::SecurityAdmin, Role::Admin])?;
    let chain_id = query
        .chain_id
        .unwrap_or_else(|| audit_chain::DEFAULT_CHAIN_ID.to_string());
    let logs = audit_chain::list(
        &state.db,
        &chain_id,
        query.limit.unwrap_or(200),
        query.offset.unwrap_or(0),
    )
    .await?;
    Ok(Json(serde_json::json!({ "logs": logs })))
}

async fn metrics() -> Response {
    match METRICS_HANDLE.get() {
        Some(handle) => (
            StatusCode::OK,
            [(
                axum::http::header::CONTENT_TYPE,
                "text/plain; version=0.0.4",
            )],
            handle.render(),
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            "metrics are disabled on this instance\n",
        )
            .into_response(),
    }
}
