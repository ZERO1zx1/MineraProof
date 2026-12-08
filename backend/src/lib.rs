pub mod config;
pub mod crypto;
pub mod error;
pub mod extensions;
pub mod middleware;
pub mod routes;
pub mod services;
pub mod state;

use axum::Router;
use config::Config;
use crypto::ed25519::sha256_bytes;
use ed25519_dalek::SigningKey;
use middleware::auth_jwt::{decoding_key, encoding_key, validation};
use sqlx::postgres::PgPoolOptions;
use state::{AppState, WsHub};
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{Any, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

/// Build the application state. This is also the fail-closed database gate:
/// KMS self-test and migrations must succeed before the server starts listening.
pub async fn build_state(cfg: Config) -> Result<AppState, anyhow::Error> {
    if !crypto::kms_envelope::self_test(&cfg.kms_kek_secret) {
        anyhow::bail!("KMS self-test failed; refusing to start with unusable key material");
    }

    let db = PgPoolOptions::new()
        .max_connections(10)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&db).await?;

    let jwt_signing = SigningKey::from_bytes(&cfg.jwt_ed25519_private_key);
    let jwt_encoding = encoding_key(&cfg.jwt_ed25519_private_key);
    let jwt_decoding = decoding_key(&jwt_signing);
    let jwt_validation = validation(&cfg);

    // COSE passports are signed by a key derived from the on-prem KEK, so the
    // passport issuer key never leaves the local trust boundary and is separate
    // from JWT signing material.
    let mut material = Vec::with_capacity(64);
    material.extend_from_slice(b"mineraproof/cose-passport-signing/v1");
    material.extend_from_slice(&cfg.kms_kek_secret);
    let passport_seed = sha256_bytes(&material);
    let passport_signing = SigningKey::from_bytes(&passport_seed);

    Ok(AppState {
        cfg: Arc::new(cfg),
        db,
        jwt_signing: Arc::new(jwt_signing),
        jwt_encoding: Arc::new(jwt_encoding),
        jwt_decoding: Arc::new(jwt_decoding),
        jwt_validation: Arc::new(jwt_validation),
        passport_signing: Arc::new(passport_signing),
        ws_hub: WsHub::default(),
        anchor: AppState::noop_anchor(),
        started_at: chrono::Utc::now(),
    })
}

pub fn build_router(state: AppState) -> Router {
    let cors = cors_layer(&state.cfg);
    let api = routes::router(state);
    Router::new().nest("/api/v1", api).layer(
        tower::ServiceBuilder::new()
            .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
            .layer(PropagateRequestIdLayer::x_request_id())
            .layer(TraceLayer::new_for_http())
            .layer(cors),
    )
}

fn cors_layer(cfg: &Config) -> CorsLayer {
    if cfg.cors_allowed_origins.is_empty() {
        if cfg.is_local() || cfg.is_test() {
            CorsLayer::permissive()
        } else {
            // Production without an allow-list means browser clients are not
            // granted cross-origin access. Native mobile/desktop clients and
            // same-origin portals are unaffected.
            CorsLayer::new()
        }
    } else {
        let origins: Vec<axum::http::HeaderValue> = cfg
            .cors_allowed_origins
            .iter()
            .filter_map(|origin| origin.parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods(Any)
            .allow_headers(Any)
    }
}
