use crate::error::AppError;
use crate::middleware::auth_jwt::AuthUser;
use crate::middleware::rate_limit;
use crate::middleware::rbac::{require_roles, Role};
use crate::services::lot_service::{
    apply_portal_revision, apply_revision, export_decision, list_lots, list_revisions,
    role_can_decide_export, role_can_write_revision, verify_pdf_hash, void_lot, ExportDecision,
    ExportOutcome, LotList, PdfVerifyResult, RevisionOutcome, VoidOutcome,
};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

pub fn router(rate_limit_enabled: bool) -> Router<AppState> {
    let reads = Router::new().route("/lots", get(list_handler));
    let verify = Router::new()
        .route("/verify/pdf-hash", post(verify_handler))
        .layer(rate_limit::policy(30, rate_limit_enabled));
    let revisions = Router::new()
        .route(
            "/lots/{code}/revisions",
            get(list_revisions_handler).post(create_revision),
        )
        .route(
            "/lots/{code}/revisions/portal",
            post(create_portal_revision),
        )
        .layer(rate_limit::policy(30, rate_limit_enabled));
    let decisions = Router::new()
        .route("/lots/{code}/export-decision", post(export_handler))
        .route("/lots/{code}/void", post(void_handler))
        .layer(rate_limit::policy(30, rate_limit_enabled));

    reads.merge(verify).merge(revisions).merge(decisions)
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    offset: Option<i64>,
}

async fn list_handler(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<LotList>, AppError> {
    let list = list_lots(
        &state,
        query.status.as_deref(),
        query.q.as_deref(),
        query.limit.unwrap_or(50),
        query.offset.unwrap_or(0),
    )
    .await?;
    Ok(Json(list))
}

async fn list_revisions_handler(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(code): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let revisions = list_revisions(&state, &code).await?;
    Ok(Json(serde_json::json!({ "revisions": revisions })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateRevisionRequest {
    #[serde(alias = "payloadJcs", alias = "payload_jcs")]
    payload: Value,
    device_sig: String,
    idempotency_key: Uuid,
    #[serde(default)]
    pdf_base64: Option<String>,
}

async fn create_revision(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(request): Json<CreateRevisionRequest>,
) -> Result<Json<RevisionOutcome>, AppError> {
    if !role_can_write_revision(user.role) {
        require_roles(
            user.role,
            &[
                Role::LabAuditor,
                Role::Weighbridge,
                Role::Admin,
                Role::SecurityAdmin,
            ],
        )?;
    }

    let payload_code = request
        .payload
        .get("lotCode")
        .or_else(|| request.payload.get("lot_code"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if payload_code != code {
        return Err(AppError::bad_request(
            "LOT_CODE_MISMATCH",
            "URL lot code does not match the signed payload",
        ));
    }

    let inspected = match request.pdf_base64.as_deref() {
        Some(encoded) => {
            let bytes = STANDARD
                .decode(encoded)
                .or_else(|_| URL_SAFE_NO_PAD.decode(encoded))
                .map_err(|_| {
                    AppError::bad_request("INVALID_PDF_ENCODING", "pdfBase64 is not valid base64")
                })?;
            let report = crate::crypto::pdf_guard::guard_pdf(&bytes)?;
            Some((report.sha256, bytes.len() as i64, report.has_clean_eof))
        }
        None => None,
    };

    let outcome = apply_revision(
        &state,
        &user,
        request.payload,
        &request.device_sig,
        request.idempotency_key,
        inspected,
    )
    .await?;
    Ok(Json(outcome))
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortalRevisionRequest {
    pdf_sha256: String,
    pdf_bytes: i64,
    #[serde(default = "default_true")]
    eof_clean: bool,
    idempotency_key: Uuid,
}

/// Web browsers never hold a passport device key, so the QR-approved portal
/// uses a server-attested revision path. Device-signed revisions continue to
/// use `POST /lots/{code}/revisions`.
async fn create_portal_revision(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(request): Json<PortalRevisionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    if user.client_type != "WEB" {
        return Err(AppError::forbidden(
            "WEB_SESSION_REQUIRED",
            "portal revisions require a WEB session",
        ));
    }
    if !role_can_write_revision(user.role) {
        require_roles(
            user.role,
            &[
                Role::LabAuditor,
                Role::Weighbridge,
                Role::Admin,
                Role::SecurityAdmin,
            ],
        )?;
    }

    let outcome = apply_portal_revision(
        &state,
        &user,
        &code,
        &request.pdf_sha256,
        request.pdf_bytes,
        request.eof_clean,
        request.idempotency_key,
    )
    .await?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "lotCode": outcome.lot_code,
        "revNo": outcome.rev_no,
        "revHash": outcome.rev_hash,
        "pdfSha256": outcome.pdf_sha256,
        "eofClean": outcome.eof_clean,
        "status": outcome.status,
        "createdAt": outcome.recorded_at,
        "idempotent": outcome.idempotent,
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VerifyPdfRequest {
    pdf_sha256: String,
    #[serde(default)]
    lot_code: Option<String>,
}

/// Public hash lookup for the marketing site verifier. Only the 64-character
/// digest is accepted; rate limiting keeps registry enumeration impractical.
async fn verify_handler(
    State(state): State<AppState>,
    Json(request): Json<VerifyPdfRequest>,
) -> Result<Json<PdfVerifyResult>, AppError> {
    let result = verify_pdf_hash(&state, &request.pdf_sha256, request.lot_code.as_deref()).await?;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportRequest {
    decision: String,
    #[serde(default)]
    note: Option<String>,
}

async fn export_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(request): Json<ExportRequest>,
) -> Result<Json<ExportOutcome>, AppError> {
    if !role_can_decide_export(user.role) {
        require_roles(
            user.role,
            &[Role::CustomsBuyer, Role::Admin, Role::SecurityAdmin],
        )?;
    }
    let decision = ExportDecision::parse(&request.decision).ok_or_else(|| {
        AppError::bad_request(
            "INVALID_EXPORT_DECISION",
            "decision must be APPROVE, HOLD or BLOCK",
        )
    })?;
    let outcome = export_decision(&state, &user, &code, decision, request.note.as_deref()).await?;
    Ok(Json(outcome))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoidRequest {
    reason: String,
}

async fn void_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(request): Json<VoidRequest>,
) -> Result<Json<VoidOutcome>, AppError> {
    require_roles(user.role, &[Role::Admin, Role::SecurityAdmin])?;
    let outcome = void_lot(&state, &user, &code, &request.reason).await?;
    Ok(Json(outcome))
}
