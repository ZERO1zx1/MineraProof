use crate::error::AppError;
use crate::middleware::auth_jwt::AuthUser;
use crate::middleware::rate_limit;
use crate::middleware::rbac::require_roles;
use crate::services::lot_service::{resolve_conflict, role_can_resolve_conflict, ConflictView};
use crate::services::sync_engine::{
    process_push, pull, SyncPullResult, SyncPushRequest, SyncPushResult,
};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;

pub fn router(rate_limit_enabled: bool) -> Router<AppState> {
    Router::new()
        .route("/sync/push", post(push))
        .route("/sync/pull", get(pull_handler))
        .route("/sync/conflicts/{id}/resolve", post(resolve))
        .layer(rate_limit::policy(60, rate_limit_enabled))
}

async fn push(
    State(state): State<AppState>,
    user: AuthUser,
    Json(request): Json<SyncPushRequest>,
) -> Result<Json<SyncPushResult>, AppError> {
    let result = process_push(&state, &user, request).await?;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
struct PullQuery {
    #[serde(default)]
    cursor: Option<String>,
}

async fn pull_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<PullQuery>,
) -> Result<Json<SyncPullResult>, AppError> {
    let cursor: Option<DateTime<Utc>> = query
        .cursor
        .as_deref()
        .map(|value| {
            DateTime::parse_from_rfc3339(value)
                .map(|parsed| parsed.with_timezone(&Utc))
                .map_err(|_| {
                    AppError::bad_request("INVALID_CURSOR", "cursor must be an RFC 3339 timestamp")
                })
        })
        .transpose()?;
    let result = pull(&state, &user, cursor).await?;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResolveRequest {
    resolution: String,
    #[serde(default)]
    note: Option<String>,
}

async fn resolve(
    State(state): State<AppState>,
    user: AuthUser,
    Path(conflict_id): Path<Uuid>,
    Json(request): Json<ResolveRequest>,
) -> Result<Json<ConflictView>, AppError> {
    if !role_can_resolve_conflict(user.role) {
        require_roles(
            user.role,
            &[
                crate::middleware::rbac::Role::LabAuditor,
                crate::middleware::rbac::Role::Admin,
                crate::middleware::rbac::Role::SecurityAdmin,
            ],
        )?;
    }
    // (role_can_resolve_conflict is the single source of truth; the guard above
    // only produces the standard RBAC error shape.)
    let view = resolve_conflict(
        &state,
        &user,
        conflict_id,
        &request.resolution,
        request.note.as_deref(),
    )
    .await?;
    Ok(Json(view))
}
