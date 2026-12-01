use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::Arc,
    time::{Duration as StdDuration, Instant},
};

use axum::{
    Json, Router,
    body::Body,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use mineraproof_trust_core::{canonicalize, sha256_hex};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use tokio::sync::{Mutex, RwLock};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
    trace::TraceLayer,
};
use uuid::Uuid;

mod auth;
mod custody;
mod domain;
mod geojson;
mod gps;
mod notifications;
mod ntag;
mod postgres;
pub mod security;

pub use notifications::run as run_notification_worker;

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const DB_READINESS_TIMEOUT: StdDuration = StdDuration::from_secs(2);

#[derive(Debug, Clone)]
pub struct ApiConfig {
    pub demo_mode: bool,
    pub trust_proxy_headers: bool,
    pub allowed_origins: Vec<String>,
    pub jwt_public_key_pem: Option<String>,
    pub jwt_private_key_pem: Option<String>,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub kms_kek: Option<[u8; 32]>,
    pub bootstrap_token: Option<String>,
    pub otp_pepper: Option<String>,
    pub turnstile_secret: Option<String>,
    pub resend_api_key: Option<String>,
    pub resend_from: Option<String>,
    pub sendsms_api_key: Option<String>,
    pub sendsms_token: Option<String>,
    pub ai_assistant_url: Option<String>,
    pub doc_parser_url: Option<String>,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            demo_mode: true,
            trust_proxy_headers: false,
            allowed_origins: vec![
                "http://localhost:3000".to_owned(),
                "http://tauri.localhost".to_owned(),
                "tauri://localhost".to_owned(),
                "https://mineraproof.vercel.app".to_owned(),
            ],
            jwt_public_key_pem: None,
            jwt_private_key_pem: None,
            jwt_issuer: "mineraproof".to_owned(),
            jwt_audience: "mineraproof-clients".to_owned(),
            kms_kek: None,
            bootstrap_token: None,
            otp_pepper: None,
            turnstile_secret: None,
            resend_api_key: None,
            resend_from: None,
            sendsms_api_key: None,
            sendsms_token: None,
            ai_assistant_url: None,
            doc_parser_url: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserRole {
    MineOperator,
    Driver,
    EnergyProvider,
    LabAuditor,
    CustomsBuyer,
    SecurityAdmin,
}

impl UserRole {
    fn parse(value: &str) -> Option<Self> {
        serde_json::from_value(Value::String(value.to_owned())).ok()
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::MineOperator => "MINE_OPERATOR",
            Self::Driver => "DRIVER",
            Self::EnergyProvider => "ENERGY_PROVIDER",
            Self::LabAuditor => "LAB_AUDITOR",
            Self::CustomsBuyer => "CUSTOMS_BUYER",
            Self::SecurityAdmin => "SECURITY_ADMIN",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AuthContext {
    pub(crate) user_id: String,
    pub(crate) role: UserRole,
    pub(crate) org_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct JwtClaims {
    sub: String,
    role: UserRole,
    org_id: String,
    exp: usize,
    nbf: usize,
    iss: String,
    aud: String,
    typ: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LotRecord {
    pub id: Uuid,
    pub lot_code: String,
    pub org_id: String,
    pub mv_license: String,
    pub net_weight_t: String,
    pub concession_geojson: Value,
    pub seal_uid_ntag424: Option<String>,
    pub latest_revision: u64,
    pub effective_revision: u64,
    pub status: String,
    pub curr_hash: String,
    pub lab_pdf_sha256: Option<String>,
    pub irec_cert_id: Option<String>,
    pub anchor_tx_hash: Option<String>,
    pub driver_user_id: Option<String>,
    pub driver_full_name: Option<String>,
    pub vehicle_plate: Option<String>,
    pub commercial_price_enc: Option<String>,
    pub completed_milestones: u32,
    pub total_milestones: u32,
    pub is_synthetic: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublicPassportDto {
    lot_code: String,
    mv_license: String,
    effective_revision: u64,
    status: String,
    lab_pdf_sha256: Option<String>,
    irec_cert_id: Option<String>,
    anchor_tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revocation_anchor_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revocation_tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revocation_chain_id: Option<i64>,
    concession_geo_json: Value,
    completed_milestones: u32,
    total_milestones: u32,
    is_synthetic: bool,
}

impl From<&LotRecord> for PublicPassportDto {
    fn from(lot: &LotRecord) -> Self {
        Self {
            lot_code: lot.lot_code.clone(),
            mv_license: lot.mv_license.clone(),
            effective_revision: lot.effective_revision,
            status: lot.status.clone(),
            lab_pdf_sha256: lot.lab_pdf_sha256.clone(),
            irec_cert_id: lot.irec_cert_id.clone(),
            anchor_tx_hash: lot.anchor_tx_hash.clone(),
            revocation_anchor_status: None,
            revocation_tx_hash: None,
            revocation_chain_id: None,
            concession_geo_json: lot.concession_geojson.clone(),
            completed_milestones: lot.completed_milestones,
            total_milestones: lot.total_milestones,
            is_synthetic: lot.is_synthetic,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    seq: u64,
    created_at: DateTime<Utc>,
    actor_id: String,
    role: UserRole,
    event_type: String,
    lot_id: Option<Uuid>,
    rev_num: Option<u64>,
    source_client: String,
    prev_hash: String,
    curr_hash: String,
    payload_jcs_sha256: String,
    sig_valid: bool,
}

#[derive(Default)]
pub(crate) struct Store {
    lots: HashMap<Uuid, LotRecord>,
    lot_codes: HashMap<String, Uuid>,
    demo_pdf_history: HashMap<Uuid, Vec<Value>>,
    audits: Vec<AuditEntry>,
    idempotency: HashMap<(String, Uuid), Value>,
}

type RateLimiter = Arc<Mutex<HashMap<(String, String), VecDeque<Instant>>>>;

#[derive(Clone)]
pub struct AppState {
    pub(crate) config: ApiConfig,
    pub(crate) store: Arc<RwLock<Store>>,
    pub(crate) pool: Option<sqlx::PgPool>,
    pub(crate) password_semaphore: Arc<tokio::sync::Semaphore>,
    rate_limiter: RateLimiter,
}

impl AppState {
    pub fn new(config: ApiConfig) -> Self {
        Self {
            config,
            store: Arc::new(RwLock::new(Store::default())),
            pool: None,
            password_semaphore: Arc::new(tokio::sync::Semaphore::new(4)),
            rate_limiter: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn with_postgres(config: ApiConfig, pool: sqlx::PgPool) -> Self {
        Self {
            config,
            store: Arc::new(RwLock::new(Store::default())),
            pool: Some(pool),
            password_semaphore: Arc::new(tokio::sync::Semaphore::new(4)),
            rate_limiter: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Seeds only the existing isolated demo mode. No PostgreSQL row, signed
    /// certificate, on-chain anchor, third-party API or live tenant is touched.
    pub async fn seed_demo_report_history(&self, mut lot: LotRecord, voided: bool) {
        assert!(self.config.demo_mode && self.pool.is_none() && lot.is_synthetic);
        let original = sha256_hex(include_bytes!(
            "../fixtures/demo-reports/assay-rev1-syn.pdf"
        ));
        let current = sha256_hex(include_bytes!(
            "../fixtures/demo-reports/assay-rev2-syn.pdf"
        ));
        lot.latest_revision = 2;
        lot.effective_revision = 2;
        lot.status = if voided {
            "VOIDED"
        } else {
            "ANCHORED_EFFECTIVE"
        }
        .to_owned();
        lot.lab_pdf_sha256 = Some(current.clone());
        let history = vec![
            json!({"revision":2,"sha256":current,"state":if voided {"VOID"} else {"VERIFIED"}}),
            json!({"revision":1,"sha256":original,"state":"SUPERSEDED"}),
        ];
        let mut store = self.store.write().await;
        store.lot_codes.insert(lot.lot_code.clone(), lot.id);
        store.lot_codes.insert(lot.mv_license.clone(), lot.id);
        store.demo_pdf_history.insert(lot.id, history);
        store.lots.insert(lot.id, lot);
    }

    pub async fn insert_fixture(&self, lot: LotRecord) {
        let mut store = self.store.write().await;
        store.lot_codes.insert(lot.lot_code.clone(), lot.id);
        store.lots.insert(lot.id, lot);
    }
}

pub fn app(state: AppState) -> Router {
    let origin_values: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|origin| origin.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origin_values))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderName::from_static("idempotency-key"),
        ]);

    Router::new()
        .merge(custody::routes())
        .merge(gps::routes())
        .route("/healthz", get(health))
        .route("/api/v1/demo/reports/{sample}", get(demo_report))
        .route("/readyz", get(ready))
        .route("/api/v1/auth/bootstrap", post(auth::bootstrap))
        .route("/api/v1/auth/login", post(auth::login))
        .route("/api/v1/auth/me", get(auth::me))
        .route("/api/v1/auth/request-otp", post(auth::request_otp))
        .route("/api/v1/auth/verify-otp", post(auth::verify_otp))
        .route("/api/v1/auth/refresh", post(auth::refresh))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route("/api/v1/auth/remote-init", post(auth::remote_init))
        .route("/api/v1/auth/remote-ws", get(auth::remote_ws))
        .route("/api/v1/auth/remote-finish", post(auth::remote_finish))
        .route("/api/v1/auth/remote-status/{jti}", get(auth::remote_status))
        .route("/api/v1/auth/remote-login", post(auth::remote_login))
        .route(
            "/api/v1/users/device-key",
            post(domain::register_device_key),
        )
        .route("/api/v1/public/passport/{lot_code}", get(public_passport))
        .route(
            "/api/v1/public/passport/{lot_code}/pdf-revisions",
            get(public_pdf_revisions),
        )
        .route(
            "/api/v1/public/qr-trust/{lot_code}/{revision}",
            get(domain::qr_trust),
        )
        .route(
            "/api/v1/admin/organizations",
            post(domain::create_organization).get(domain::list_organizations),
        )
        .route(
            "/api/v1/admin/organizations/{id}/rotate-key",
            post(domain::rotate_organization_key),
        )
        .route(
            "/api/v1/admin/users",
            post(domain::create_user).get(domain::list_users),
        )
        .route(
            "/api/v1/admin/sync-conflicts",
            get(domain::list_sync_conflicts),
        )
        .route(
            "/api/v1/admin/sync-conflicts/{id}/resolve",
            post(domain::resolve_sync_conflict),
        )
        .route("/api/v1/admin/ntag-tags", post(domain::provision_ntag))
        .route(
            "/api/v1/tools/weighbridge/validate",
            post(domain::validate_weighbridge_csv).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/api/v1/tools/weighbridge/import",
            post(domain::import_weighbridge_rows),
        )
        .route("/api/v1/lots", post(create_lot).get(list_lots))
        .route("/api/v1/lots/{id}", get(get_lot))
        .route(
            "/api/v1/lots/{id}/compliance-question",
            post(domain::compliance_question).layer(DefaultBodyLimit::max(24 * 1024)),
        )
        .route(
            "/api/v1/lots/{id}/contract",
            post(domain::create_contract).get(domain::get_contract),
        )
        .route(
            "/api/v1/lots/{id}/contract/buyer-sign",
            post(domain::buyer_sign_contract),
        )
        .route("/api/v1/lots/{id}/energy", post(domain::attach_energy))
        .route(
            "/api/v1/lots/{id}/assign-evidence",
            post(domain::assign_evidence),
        )
        .route(
            "/api/v1/lots/{id}/assign-driver",
            post(domain::assign_driver),
        )
        .route(
            "/api/v1/lots/{id}/assay-parse",
            post(domain::assay_parse).layer(DefaultBodyLimit::max(51 * 1024 * 1024)),
        )
        .route("/api/v1/lots/{id}/assay-sign", post(domain::assay_sign))
        .route(
            "/api/v1/lots/{id}/export-gate",
            get(domain::export_gate_review).post(domain::export_gate),
        )
        .route(
            "/api/v1/lots/{id}/gps",
            get(domain::list_gps_checkpoints).post(domain::gps_checkpoint),
        )
        .route(
            "/api/v1/lots/{id}/messages",
            post(domain::post_message).get(domain::get_messages),
        )
        .route("/api/v1/sync/push", post(sync_push))
        .route("/api/v1/sync/pull", get(domain::sync_pull))
        .route("/api/v1/audit/logs", get(audit_logs))
        .route("/api/v1/audit/verify", get(domain::audit_verify))
        .route("/api/v1/audit/export/{lot_id}", get(domain::audit_export))
        .layer(RequestBodyLimitLayer::new(51 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn_with_state(state.clone(), rate_limit))
        .with_state(state)
}

async fn rate_limit(State(state): State<AppState>, request: Request<Body>, next: Next) -> Response {
    if request.method() == Method::OPTIONS {
        return next.run(request).await;
    }
    let path = request.uri().path();
    let (bucket, limit, window) = if path == "/api/v1/auth/request-otp" {
        ("otp", 1_usize, StdDuration::from_secs(60))
    } else if path == "/api/v1/auth/login" {
        ("login", 10, StdDuration::from_secs(5 * 60))
    } else {
        ("general", 120, StdDuration::from_secs(60))
    };
    let socket_peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(address)| address.ip().to_string())
        .unwrap_or_else(|| "local-test".to_owned());
    let peer = if state.config.trust_proxy_headers {
        request
            .headers()
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .filter(|value| value.parse::<std::net::IpAddr>().is_ok())
            .map(str::to_owned)
            .unwrap_or(socket_peer)
    } else {
        socket_peer
    };
    let now = Instant::now();
    let mut limiter = state.rate_limiter.lock().await;
    if limiter.len() >= 10_000 {
        let maximum_window = StdDuration::from_secs(5 * 60);
        limiter.retain(|_, entries| {
            entries
                .back()
                .is_some_and(|created| now.duration_since(*created) < maximum_window)
        });
    }
    if limiter.len() >= 100_000 && !limiter.contains_key(&(peer.clone(), bucket.to_owned())) {
        return ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "RATE_LIMIT_CAPACITY_REACHED",
            Value::Null,
        )
        .into_response();
    }
    let entries = limiter
        .entry((peer, bucket.to_owned()))
        .or_insert_with(VecDeque::new);
    while entries
        .front()
        .is_some_and(|created| now.duration_since(*created) >= window)
    {
        entries.pop_front();
    }
    if entries.len() >= limit {
        return ApiError::new(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", Value::Null)
            .into_response();
    }
    entries.push_back(now);
    drop(limiter);
    next.run(request).await
}

async fn health() -> Json<Value> {
    Json(json!({"status":"ok","service":"mineraproof-api-gateway"}))
}

async fn demo_report(
    State(state): State<AppState>,
    Path(sample): Path<String>,
) -> Result<Response, ApiError> {
    if !state.config.demo_mode || state.pool.is_some() {
        return Err(ApiError::not_found("REPORT_NOT_FOUND"));
    }
    let pdf: &'static [u8] = match sample.as_str() {
        "original" => include_bytes!("../fixtures/demo-reports/assay-rev1-syn.pdf"),
        "current" => include_bytes!("../fixtures/demo-reports/assay-rev2-syn.pdf"),
        "mismatch" => include_bytes!("../fixtures/demo-reports/assay-mismatch-syn.pdf"),
        _ => return Err(ApiError::not_found("REPORT_NOT_FOUND")),
    };
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, "application/pdf"),
            (axum::http::header::CACHE_CONTROL, "no-store"),
        ],
        pdf,
    )
        .into_response())
}

async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let (status, mode, database) = match (state.config.demo_mode, &state.pool) {
        (true, None) => (StatusCode::OK, "synthetic", "not_required"),
        (true, Some(_)) => (StatusCode::SERVICE_UNAVAILABLE, "synthetic", "unexpected"),
        (false, None) => (StatusCode::SERVICE_UNAVAILABLE, "production", "unavailable"),
        (false, Some(pool)) => {
            // One budget covers both acquiring the connection and the round trip.
            let result = tokio::time::timeout(
                DB_READINESS_TIMEOUT,
                sqlx::query_scalar::<_, i32>("select 1").fetch_one(pool),
            )
            .await;
            if matches!(result, Ok(Ok(1))) {
                (StatusCode::OK, "production", "ok")
            } else {
                (StatusCode::SERVICE_UNAVAILABLE, "production", "unavailable")
            }
        }
    };
    let readiness = if status.is_success() {
        "ready"
    } else {
        "not_ready"
    };
    (
        status,
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "status":readiness,
            "service":"mineraproof-api-gateway",
            "mode":mode,
            "database":database,
        })),
    )
}

async fn public_passport(
    State(state): State<AppState>,
    Path(lot_code): Path<String>,
    Query(sun): Query<SunQuery>,
) -> Result<Json<PublicPassportDto>, ApiError> {
    let supplied = [
        sun.sun_uid.as_ref(),
        sun.sun_ctr.as_ref(),
        sun.sun_cmac.as_ref(),
    ]
    .into_iter()
    .filter(|value| value.is_some())
    .count();
    if supplied != 0 {
        if supplied != 3 {
            return Err(ApiError::bad_request("INCOMPLETE_NTAG_SUN"));
        }
        let pool = state.pool.as_ref().ok_or_else(|| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "NTAG_SDM_NOT_CONFIGURED",
                json!({"fallback":"SCAN_SIGNED_QR"}),
            )
        })?;
        let key = state.config.kms_kek.as_ref().ok_or_else(|| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "NTAG_SDM_NOT_CONFIGURED",
                json!({"fallback":"SCAN_SIGNED_QR"}),
            )
        })?;
        postgres::verify_ntag_sun(
            pool,
            key,
            &lot_code,
            sun.sun_uid.as_deref().expect("three SUN fields checked"),
            sun.sun_ctr.as_deref().expect("three SUN fields checked"),
            sun.sun_cmac.as_deref().expect("three SUN fields checked"),
        )
        .await?;
    }
    if let Some(pool) = &state.pool {
        return Ok(Json(postgres::public_passport(pool, &lot_code).await?));
    }
    let store = state.store.read().await;
    let id = store
        .lot_codes
        .get(&lot_code)
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    let lot = store
        .lots
        .get(id)
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    Ok(Json(PublicPassportDto::from(lot)))
}

async fn public_pdf_revisions(
    State(state): State<AppState>,
    Path(lot_code): Path<String>,
) -> Result<Json<Value>, ApiError> {
    if lot_code.is_empty() || lot_code.len() > 64 {
        return Err(ApiError::bad_request("INVALID_LOT_CODE"));
    }
    if let Some(pool) = &state.pool {
        return Ok(Json(postgres::public_pdf_revisions(pool, &lot_code).await?));
    }
    let store = state.store.read().await;
    let lot = store
        .lot_codes
        .get(&lot_code)
        .and_then(|id| store.lots.get(id))
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    if let Some(items) = store.demo_pdf_history.get(&lot.id) {
        return Ok(Json(
            json!({"lotCode":lot.lot_code,"items":items,"truncated":false}),
        ));
    }
    let items: Vec<_> = lot
        .lab_pdf_sha256
        .as_ref()
        .filter(|_| lot.status == "ANCHORED_EFFECTIVE" || lot.status == "VOIDED")
        .map(|hash| {
            json!({"revision":lot.effective_revision,"sha256":hash,
            "state": if lot.status == "VOIDED" { "VOID" } else { "VERIFIED" }})
        })
        .into_iter()
        .collect();
    Ok(Json(
        json!({"lotCode":lot.lot_code,"items":items,"truncated":false}),
    ))
}

#[derive(Debug, Default, Deserialize)]
struct SunQuery {
    sun_uid: Option<String>,
    sun_ctr: Option<String>,
    sun_cmac: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateLotRequest {
    pub(crate) lot_code: String,
    pub(crate) mv_license: String,
    pub(crate) net_weight_t: String,
    pub(crate) seal_uid_ntag424: Option<String>,
    pub(crate) concession_geojson: Value,
    pub(crate) jcs_payload: Value,
    pub(crate) mine_sig: String,
}

async fn create_lot(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateLotRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let auth = authorize(&headers, &state, &[UserRole::MineOperator])?;
    let idempotency_key = header_uuid(&headers, "idempotency-key")?;
    geojson::validate_concession(&request.concession_geojson).map_err(ApiError::unprocessable)?;
    if !is_canonical_decimal(&request.net_weight_t, false) {
        return Err(ApiError::unprocessable("INVALID_NET_WEIGHT"));
    }
    if !request.mv_license.starts_with("MV-") {
        return Err(ApiError::unprocessable("INVALID_MV_LICENSE"));
    }
    let expected_payload = json!({
        "lot_code": request.lot_code.clone(),
        "mv_license": request.mv_license.clone(),
        "net_weight_t": request.net_weight_t.clone(),
        "seal_uid_ntag424": request.seal_uid_ntag424.clone(),
        "concession_geojson": request.concession_geojson.clone(),
    });
    if request.jcs_payload != expected_payload {
        return Err(ApiError::unprocessable("SIGNED_PAYLOAD_MISMATCH"));
    }
    let canonical = canonicalize(&expected_payload).map_err(|error| {
        ApiError::unprocessable_detail("INVALID_CANONICAL_PAYLOAD", error.to_string())
    })?;
    let curr_hash = sha256_hex(&canonical);
    if let Some(pool) = &state.pool {
        let response = postgres::create_lot(
            pool,
            &state.config,
            &auth,
            idempotency_key,
            request,
            curr_hash,
        )
        .await?;
        return Ok(response);
    }
    let mut store = state.store.write().await;
    let cache_key = (auth.user_id.clone(), idempotency_key);
    if let Some(cached) = store.idempotency.get(&cache_key) {
        return Ok((StatusCode::OK, Json(cached.clone())));
    }
    if store.lot_codes.contains_key(&request.lot_code) {
        return Err(ApiError::conflict("DUPLICATE"));
    }
    let id = Uuid::new_v4();
    let lot = LotRecord {
        id,
        lot_code: request.lot_code.clone(),
        org_id: auth.org_id.clone(),
        mv_license: request.mv_license,
        net_weight_t: request.net_weight_t,
        concession_geojson: request.concession_geojson,
        seal_uid_ntag424: request.seal_uid_ntag424,
        latest_revision: 0,
        effective_revision: 0,
        status: "SIGNED_PENDING_SYNC".to_owned(),
        curr_hash: curr_hash.clone(),
        lab_pdf_sha256: None,
        irec_cert_id: None,
        anchor_tx_hash: None,
        driver_user_id: None,
        driver_full_name: None,
        vehicle_plate: None,
        commercial_price_enc: None,
        completed_milestones: 1,
        total_milestones: 5,
        is_synthetic: false,
    };
    store.lot_codes.insert(request.lot_code, id);
    store.lots.insert(id, lot);
    append_audit(
        &mut store,
        &auth,
        AuditInput {
            event_type: "LOT_CREATED",
            lot_id: Some(id),
            rev_num: Some(0),
            source_client: "WEB_PORTAL",
            payload: &request.jcs_payload,
            sig_valid: !request.mine_sig.is_empty(),
        },
    )?;
    let response = json!({"lot_id":id,"rev":0,"curr_hash":curr_hash});
    store.idempotency.insert(cache_key, response.clone());
    Ok((StatusCode::CREATED, Json(response)))
}

async fn list_lots(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &ALL_ROLES)?;
    if let Some(pool) = &state.pool {
        let actor_id = Uuid::parse_str(&auth.user_id).ok();
        let org_id = Uuid::parse_str(&auth.org_id).ok();
        let rows = sqlx::query(
            r#"select distinct l.id,l.lot_code,l.mv_license,l.status::text as status,
                      l.latest_revision,l.effective_revision,l.created_at
               from public.lots l
               left join public.lot_contracts c on c.lot_id=l.id
               left join public.contract_milestones m on m.lot_id=l.id
               where $1='SECURITY_ADMIN'
                  or ($1='MINE_OPERATOR' and l.org_id=$2)
                  or ($1='DRIVER' and l.driver_user_id=$3)
                  or ($1='CUSTOMS_BUYER' and c.buyer_org_id=$2)
                  or ($1 in ('ENERGY_PROVIDER','LAB_AUDITOR')
                      and m.assigned_role::text=$1
                      and m.assigned_user_id=$3)
               order by l.created_at desc,l.id
               limit 500"#,
        )
        .bind(auth.role.as_str())
        .bind(org_id)
        .bind(actor_id)
        .fetch_all(pool)
        .await
        .map_err(ApiError::internal)?;
        let items = rows
            .into_iter()
            .map(|row| {
                Ok(json!({
                    "id": row.try_get::<Uuid,_>("id").map_err(ApiError::internal)?,
                    "lot_code": row.try_get::<String,_>("lot_code").map_err(ApiError::internal)?,
                    "mv_license": row.try_get::<String,_>("mv_license").map_err(ApiError::internal)?,
                    "status": row.try_get::<String,_>("status").map_err(ApiError::internal)?,
                    "latest_revision": row.try_get::<i32,_>("latest_revision").map_err(ApiError::internal)?,
                    "effective_revision": row.try_get::<i32,_>("effective_revision").map_err(ApiError::internal)?,
                    "created_at": row.try_get::<DateTime<Utc>,_>("created_at").map_err(ApiError::internal)?,
                }))
            })
            .collect::<Result<Vec<_>, ApiError>>()?;
        return Ok(Json(json!({"items":items})));
    }
    let store = state.store.read().await;
    let mut items = store
        .lots
        .values()
        .filter(|lot| match auth.role {
            UserRole::SecurityAdmin => true,
            UserRole::MineOperator => lot.org_id == auth.org_id,
            UserRole::Driver => lot.driver_user_id.as_deref() == Some(auth.user_id.as_str()),
            _ => true,
        })
        .map(|lot| {
            json!({
                "id":lot.id,
                "lot_code":lot.lot_code,
                "mv_license":lot.mv_license,
                "status":lot.status,
                "latest_revision":lot.latest_revision,
                "effective_revision":lot.effective_revision,
            })
        })
        .collect::<Vec<_>>();
    items.sort_by(|a, b| b["lot_code"].as_str().cmp(&a["lot_code"].as_str()));
    Ok(Json(json!({"items":items})))
}

async fn get_lot(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(&headers, &state, &ALL_ROLES)?;
    if let Some(pool) = &state.pool {
        return Ok(Json(postgres::get_lot(pool, id, &auth).await?));
    }
    let store = state.store.read().await;
    let lot = store
        .lots
        .get(&id)
        .ok_or_else(|| ApiError::not_found("LOT_NOT_FOUND"))?;
    if auth.role == UserRole::Driver && lot.driver_user_id.as_deref() != Some(&auth.user_id) {
        return Err(ApiError::forbidden("LOT_NOT_ASSIGNED"));
    }
    let mut value = serde_json::to_value(lot).map_err(ApiError::internal)?;
    let object = value.as_object_mut().expect("lot serializes as object");
    if matches!(
        auth.role,
        UserRole::Driver | UserRole::EnergyProvider | UserRole::LabAuditor
    ) {
        object.remove("commercial_price_enc");
    }
    if auth.role != UserRole::SecurityAdmin && auth.org_id != lot.org_id {
        object.remove("driver_full_name");
        object.remove("vehicle_plate");
    }
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
pub(crate) struct SyncPushRequest {
    pub(crate) device_id: Uuid,
    pub(crate) mutations: Vec<SyncMutation>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SyncMutation {
    pub(crate) idempotency_key: Uuid,
    pub(crate) lot_id: Uuid,
    pub(crate) parent_hash: String,
    pub(crate) jcs_payload: Value,
    pub(crate) sig: String,
}

async fn sync_push(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<SyncPushRequest>,
) -> Result<Json<Value>, ApiError> {
    let auth = authorize(
        &headers,
        &state,
        &[UserRole::MineOperator, UserRole::Driver],
    )?;
    if let Some(pool) = &state.pool {
        let (body, has_conflicts) =
            postgres::sync_push(pool, &state.config, &auth, request).await?;
        if has_conflicts {
            return Err(ApiError::new(StatusCode::CONFLICT, "SYNC_CONFLICT", body));
        }
        return Ok(Json(body));
    }
    let mut store = state.store.write().await;
    let mut synced = Vec::new();
    let mut conflicts = Vec::new();
    for mutation in request.mutations {
        let cache_key = (request.device_id.to_string(), mutation.idempotency_key);
        if let Some(cached) = store.idempotency.get(&cache_key) {
            synced.push(cached.clone());
            continue;
        }
        let Some(lot) = store.lots.get(&mutation.lot_id) else {
            conflicts.push(json!({"lot_id":mutation.lot_id,"code":"LOT_NOT_FOUND"}));
            continue;
        };
        if lot.curr_hash != mutation.parent_hash {
            let conflict_id = Uuid::new_v4();
            let conflict = json!({
                "code":"SYNC_CONFLICT",
                "lot_id":mutation.lot_id,
                "server_head_hash":lot.curr_hash,
                "server_revision":lot.latest_revision,
                "conflict_id":conflict_id,
            });
            conflicts.push(conflict);
            append_audit(
                &mut store,
                &auth,
                AuditInput {
                    event_type: "SYNC_CONFLICT",
                    lot_id: Some(mutation.lot_id),
                    rev_num: None,
                    source_client: "ANDROID_APK",
                    payload: &mutation.jcs_payload,
                    sig_valid: false,
                },
            )?;
            continue;
        }
        if mutation.sig.is_empty() {
            return Err(ApiError::unprocessable("INVALID_SIGNATURE"));
        }
        let new_hash = sha256_hex(&canonicalize(&mutation.jcs_payload).map_err(|error| {
            ApiError::unprocessable_detail("INVALID_CANONICAL_PAYLOAD", error.to_string())
        })?);
        let lot = store.lots.get_mut(&mutation.lot_id).expect("checked above");
        lot.latest_revision += 1;
        lot.curr_hash = new_hash.clone();
        lot.status = "QUEUED_FOR_ANCHOR".to_owned();
        let result = json!({
            "lot_id":mutation.lot_id,
            "revision":lot.latest_revision,
            "curr_hash":new_hash,
            "idempotency_key":mutation.idempotency_key,
        });
        store.idempotency.insert(cache_key, result.clone());
        synced.push(result);
    }
    if conflicts.is_empty() {
        Ok(Json(json!({"synced":synced,"conflicts":[]})))
    } else {
        Err(ApiError::new(
            StatusCode::CONFLICT,
            "SYNC_CONFLICT",
            json!({"synced":synced,"conflicts":conflicts}),
        ))
    }
}

async fn audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    authorize(&headers, &state, &[UserRole::SecurityAdmin])?;
    if let Some(pool) = &state.pool {
        return Ok(Json(postgres::audit_logs(pool).await?));
    }
    let store = state.store.read().await;
    let chain_valid = verify_audit_chain(&store.audits);
    Ok(Json(
        json!({"items":store.audits,"chain_valid":chain_valid}),
    ))
}

struct AuditInput<'a> {
    event_type: &'a str,
    lot_id: Option<Uuid>,
    rev_num: Option<u64>,
    source_client: &'a str,
    payload: &'a Value,
    sig_valid: bool,
}

fn append_audit(
    store: &mut Store,
    auth: &AuthContext,
    input: AuditInput<'_>,
) -> Result<(), ApiError> {
    let seq = store.audits.len() as u64 + 1;
    let created_at = Utc::now();
    let prev_hash = store
        .audits
        .last()
        .map(|entry| entry.curr_hash.clone())
        .unwrap_or_else(|| GENESIS_HASH.to_owned());
    let payload_jcs_sha256 = sha256_hex(&canonicalize(input.payload).map_err(|error| {
        ApiError::unprocessable_detail("INVALID_AUDIT_PAYLOAD", error.to_string())
    })?);
    let chain_material = format!(
        "{prev_hash}{seq}{}{actor}{event_type}{payload_jcs_sha256}",
        created_at.to_rfc3339(),
        actor = auth.user_id,
        event_type = input.event_type,
    );
    let curr_hash = sha256_hex(chain_material.as_bytes());
    store.audits.push(AuditEntry {
        seq,
        created_at,
        actor_id: auth.user_id.clone(),
        role: auth.role,
        event_type: input.event_type.to_owned(),
        lot_id: input.lot_id,
        rev_num: input.rev_num,
        source_client: input.source_client.to_owned(),
        prev_hash,
        curr_hash,
        payload_jcs_sha256,
        sig_valid: input.sig_valid,
    });
    Ok(())
}

fn verify_audit_chain(entries: &[AuditEntry]) -> bool {
    let mut previous = GENESIS_HASH;
    for entry in entries {
        if entry.prev_hash != previous {
            return false;
        }
        let material = format!(
            "{}{seq}{}{actor}{event_type}{payload_hash}",
            entry.prev_hash,
            entry.created_at.to_rfc3339(),
            seq = entry.seq,
            actor = entry.actor_id,
            event_type = entry.event_type,
            payload_hash = entry.payload_jcs_sha256,
        );
        if sha256_hex(material.as_bytes()) != entry.curr_hash {
            return false;
        }
        previous = &entry.curr_hash;
    }
    true
}

fn authorize(
    headers: &HeaderMap,
    state: &AppState,
    allowed: &[UserRole],
) -> Result<AuthContext, ApiError> {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| ApiError::unauthorized("MISSING_BEARER_TOKEN"))?;

    let context = if state.config.demo_mode {
        let mut parts = token.split(':');
        let valid_prefix = parts.next() == Some("demo");
        let role = parts.next().and_then(UserRole::parse);
        let user_id = parts.next();
        let org_id = parts.next();
        if !valid_prefix || parts.next().is_some() {
            return Err(ApiError::unauthorized("INVALID_DEMO_TOKEN"));
        }
        AuthContext {
            role: role.ok_or_else(|| ApiError::unauthorized("INVALID_ROLE"))?,
            user_id: user_id
                .ok_or_else(|| ApiError::unauthorized("INVALID_SUBJECT"))?
                .to_owned(),
            org_id: org_id
                .ok_or_else(|| ApiError::unauthorized("INVALID_ORG"))?
                .to_owned(),
        }
    } else {
        let pem = state
            .config
            .jwt_public_key_pem
            .as_deref()
            .ok_or_else(|| ApiError::internal("JWT public key is not configured"))?;
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_issuer(&[&state.config.jwt_issuer]);
        validation.set_audience(&[&state.config.jwt_audience]);
        validation.validate_exp = true;
        validation.validate_nbf = true;
        let claims = decode::<JwtClaims>(
            token,
            &DecodingKey::from_ed_pem(pem.as_bytes()).map_err(ApiError::internal)?,
            &validation,
        )
        .map_err(|_| ApiError::unauthorized("INVALID_ACCESS_TOKEN"))?
        .claims;
        if claims.typ != "access" {
            return Err(ApiError::unauthorized("INVALID_ACCESS_TOKEN"));
        }
        AuthContext {
            user_id: claims.sub,
            role: claims.role,
            org_id: claims.org_id,
        }
    };
    if !allowed.contains(&context.role) {
        return Err(ApiError::forbidden("FORBIDDEN"));
    }
    Ok(context)
}

fn header_uuid(headers: &HeaderMap, name: &str) -> Result<Uuid, ApiError> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| ApiError::bad_request("INVALID_IDEMPOTENCY_KEY"))
}

const ALL_ROLES: [UserRole; 6] = [
    UserRole::MineOperator,
    UserRole::Driver,
    UserRole::EnergyProvider,
    UserRole::LabAuditor,
    UserRole::CustomsBuyer,
    UserRole::SecurityAdmin,
];

/// Canonical decimal grammar used for signed mass, energy, and emissions
/// fields. Floats/scientific notation are deliberately rejected so hashing and
/// later database accounting cannot change the submitted value.
pub(crate) fn is_canonical_decimal(value: &str, allow_zero: bool) -> bool {
    let value = value.trim();
    let mut parts = value.split('.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some()
        || integer.is_empty()
        || !integer.bytes().all(|byte| byte.is_ascii_digit())
        || (integer.len() > 1 && integer.starts_with('0'))
        || fraction.is_some_and(|digits| {
            digits.is_empty()
                || digits.len() > 3
                || !digits.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return false;
    }
    if allow_zero {
        return true;
    }
    integer.bytes().any(|byte| byte != b'0')
        || fraction.is_some_and(|digits| digits.bytes().any(|byte| byte != b'0'))
}

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    detail: Value,
}

impl ApiError {
    pub(crate) fn new(status: StatusCode, code: &'static str, detail: Value) -> Self {
        Self {
            status,
            code,
            detail,
        }
    }
    pub(crate) fn bad_request(code: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, Value::Null)
    }
    pub(crate) fn unauthorized(code: &'static str) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, code, Value::Null)
    }
    pub(crate) fn forbidden(code: &'static str) -> Self {
        Self::new(StatusCode::FORBIDDEN, code, Value::Null)
    }
    pub(crate) fn not_found(code: &'static str) -> Self {
        Self::new(StatusCode::NOT_FOUND, code, Value::Null)
    }
    pub(crate) fn conflict(code: &'static str) -> Self {
        Self::new(StatusCode::CONFLICT, code, Value::Null)
    }
    pub(crate) fn unprocessable(code: &'static str) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, code, Value::Null)
    }
    pub(crate) fn unprocessable_detail(code: &'static str, detail: String) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            code,
            Value::String(detail),
        )
    }
    pub(crate) fn internal(error: impl std::fmt::Display) -> Self {
        tracing::error!(error = %error, "internal API error");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            Value::Null,
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({"code":self.code,"detail":self.detail})),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;

    fn fixture() -> LotRecord {
        LotRecord {
            id: Uuid::parse_str("018f84dc-aaaa-7bbb-8ccc-000000000001").unwrap(),
            lot_code: "MN-CU-2026-0001".to_owned(),
            org_id: "mine-org".to_owned(),
            mv_license: "MV-123456".to_owned(),
            net_weight_t: "22.3500".to_owned(),
            concession_geojson: json!({"type":"Polygon","coordinates":[[[104.0,43.0],[105.0,43.0],[105.0,44.0],[104.0,43.0]]]}),
            seal_uid_ntag424: Some("04A1B2C3D4E5F6".to_owned()),
            latest_revision: 1,
            effective_revision: 1,
            status: "ANCHORED_EFFECTIVE".to_owned(),
            curr_hash: "a".repeat(64),
            lab_pdf_sha256: Some("b".repeat(64)),
            irec_cert_id: Some("OLOLT-SYN-001".to_owned()),
            anchor_tx_hash: Some(format!("0x{}", "c".repeat(64))),
            driver_user_id: Some("driver-1".to_owned()),
            driver_full_name: Some("Нууц Жолооч".to_owned()),
            vehicle_plate: Some("1234УБА".to_owned()),
            commercial_price_enc: Some("ciphertext-not-a-price".to_owned()),
            completed_milestones: 4,
            total_milestones: 5,
            is_synthetic: true,
        }
    }

    async fn body_json(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn probe(router: &Router, uri: &str) -> Response {
        router
            .clone()
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    fn production_config() -> ApiConfig {
        ApiConfig {
            demo_mode: false,
            ..ApiConfig::default()
        }
    }

    #[tokio::test]
    async fn example_pdfs_are_available_only_in_isolated_demo_mode() {
        let path = "/api/v1/demo/reports/current";
        let live = app(AppState::new(production_config()));
        assert_eq!(probe(&live, path).await.status(), StatusCode::NOT_FOUND);
        let demo = app(AppState::new(ApiConfig::default()));
        assert_eq!(
            probe(&demo, "/api/v1/demo/reports/unknown").await.status(),
            StatusCode::NOT_FOUND
        );
        let response = probe(&demo, path).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "application/pdf");
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        assert_eq!(
            &bytes[..],
            include_bytes!("../fixtures/demo-reports/assay-rev2-syn.pdf")
        );
    }

    #[tokio::test]
    async fn readiness_marks_synthetic_mode_ready_without_database() {
        let router = app(AppState::new(ApiConfig::default()));
        let response = probe(&router, "/readyz").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[axum::http::header::CACHE_CONTROL],
            "no-store"
        );
        assert_eq!(
            body_json(response).await,
            json!({"status":"ready","service":"mineraproof-api-gateway","mode":"synthetic","database":"not_required"}),
        );
    }

    #[tokio::test]
    async fn missing_production_pool_is_not_ready() {
        let router = app(AppState::new(production_config()));
        let response = probe(&router, "/readyz").await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body_json(response).await["database"], "unavailable");
    }

    #[tokio::test]
    async fn readiness_fails_closed_but_liveness_survives_a_closed_pool() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://local:local@127.0.0.1/test")
            .unwrap();
        pool.close().await;
        let router = app(AppState::with_postgres(production_config(), pool));

        let response = probe(&router, "/readyz").await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            body_json(response).await,
            json!({"status":"not_ready","service":"mineraproof-api-gateway","mode":"production","database":"unavailable"}),
        );
        let response = probe(&router, "/healthz").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            body_json(response).await,
            json!({"status":"ok","service":"mineraproof-api-gateway"})
        );
    }

    #[tokio::test]
    #[ignore = "requires MINERAPROOF_GPS_TEST_DATABASE_URL (disposable PostgreSQL)"]
    async fn readiness_recovers_when_a_real_postgres_connection_becomes_available() {
        let url = std::env::var("MINERAPROOF_GPS_TEST_DATABASE_URL").unwrap();
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .unwrap();
        let router = app(AppState::with_postgres(production_config(), pool.clone()));
        let response = probe(&router, "/readyz").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_json(response).await["database"], "ok");

        // Holding the only slot exercises the HTTP deadline, not SQLx's longer
        // default pool-acquisition timeout.
        let held = pool.acquire().await.unwrap();
        let response = tokio::time::timeout(StdDuration::from_secs(5), probe(&router, "/readyz"))
            .await
            .expect("readiness exceeded its short database budget");
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body_json(response).await["database"], "unavailable");
        drop(held);
        assert_eq!(probe(&router, "/readyz").await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn public_passport_redacts_pii_and_price() {
        let state = AppState::new(ApiConfig::default());
        state.insert_fixture(fixture()).await;
        let response = app(state)
            .oneshot(
                Request::get("/api/v1/public/passport/MN-CU-2026-0001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        let serialized = body.to_string();
        assert!(!serialized.contains("Нууц Жолооч"));
        assert!(!serialized.contains("1234УБА"));
        assert!(!serialized.contains("commercial"));
    }

    #[tokio::test]
    async fn driver_never_receives_commercial_terms() {
        let state = AppState::new(ApiConfig::default());
        let lot = fixture();
        let id = lot.id;
        state.insert_fixture(lot).await;
        let response = app(state)
            .oneshot(
                Request::get(format!("/api/v1/lots/{id}"))
                    .header("authorization", "Bearer demo:DRIVER:driver-1:transport-org")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            !body_json(response)
                .await
                .to_string()
                .contains("commercial_price_enc")
        );
    }

    #[tokio::test]
    async fn offline_fork_returns_sync_conflict() {
        let state = AppState::new(ApiConfig::default());
        let lot = fixture();
        let lot_id = lot.id;
        state.insert_fixture(lot).await;
        let body = json!({
            "device_id":Uuid::new_v4(),
            "mutations":[{
                "idempotency_key":Uuid::new_v4(),
                "lot_id":lot_id,
                "parent_hash":"0".repeat(64),
                "jcs_payload":{"net_weight_t":"22.3500"},
                "sig":"present"
            }]
        });
        let response = app(state)
            .oneshot(
                Request::post("/api/v1/sync/push")
                    .header(
                        "authorization",
                        "Bearer demo:MINE_OPERATOR:mine-user:mine-org",
                    )
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(body_json(response).await["code"], "SYNC_CONFLICT");
    }

    #[test]
    fn decimal_validation_rejects_float_ambiguity() {
        assert!(is_canonical_decimal("22.350", false));
        assert!(!is_canonical_decimal("2.235e1", false));
        assert!(!is_canonical_decimal("022.350", false));
        assert!(!is_canonical_decimal("0.000", false));
        assert!(is_canonical_decimal("0", true));
    }
}
