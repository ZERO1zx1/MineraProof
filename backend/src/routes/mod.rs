pub mod auth;
pub mod lots;
pub mod mobile;
pub mod ops;
pub mod sync;

use crate::state::AppState;
use axum::Router;

/// Compose every API surface. Each module owns its per-endpoint rate limits.
pub fn router(state: AppState) -> Router {
    let rate_limit_enabled = state.cfg.rate_limit_enabled;
    Router::new()
        .merge(auth::router(rate_limit_enabled))
        .merge(mobile::router(rate_limit_enabled))
        .merge(sync::router(rate_limit_enabled))
        .merge(lots::router(rate_limit_enabled))
        .merge(ops::router(rate_limit_enabled))
        .with_state(state)
}
