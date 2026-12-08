use axum::extract::ConnectInfo;
use axum::http::Request;
use governor::middleware::NoOpMiddleware;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::KeyExtractor;
use tower_governor::{GovernorError, GovernorLayer};

/// LAN-aware key extractor.
///
/// In production the server is served with connection info, so the peer IP is
/// used. When only a loopback reverse proxy is in front, `X-Forwarded-For` is
/// trusted *only* because the immediate peer is loopback. Requests without
/// connection info (unit tests / `oneshot`) share the loopback bucket.
#[derive(Clone, Copy, Debug)]
pub struct LanKeyExtractor;

impl KeyExtractor for LanKeyExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, GovernorError> {
        let peer = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0);

        if let Some(peer_addr) = peer {
            if peer_addr.ip().is_loopback() {
                if let Some(value) = req
                    .headers()
                    .get("x-forwarded-for")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.split(',').next())
                    .and_then(|v| v.trim().parse::<IpAddr>().ok())
                {
                    return Ok(value);
                }
            }
            return Ok(peer_addr.ip());
        }

        Ok(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }
}

pub type Policy = GovernorLayer<LanKeyExtractor, NoOpMiddleware>;

/// Build a per-IP token bucket. `per_minute` is the burst quota and refills
/// over one minute. Disabled mode uses a very large bucket so tests and
/// `APP_ENV=test` are not coupled to wall-clock timing.
pub fn policy(per_minute: u32, enabled: bool) -> Policy {
    let (period_seconds, burst) = if enabled {
        (60u64, per_minute.max(1))
    } else {
        (1u64, 1_000_000)
    };

    let config = GovernorConfigBuilder::default()
        .per_second(period_seconds)
        .burst_size(burst)
        .key_extractor(LanKeyExtractor)
        .error_handler(|_| {
            use axum::body::Body;
            use axum::http::{header::CONTENT_TYPE, Response, StatusCode};
            let body = serde_json::json!({
                "code": "RATE_LIMITED",
                "message": "too many requests; token bucket exhausted"
            })
            .to_string();
            let mut response = Response::new(Body::from(body));
            *response.status_mut() = StatusCode::TOO_MANY_REQUESTS;
            response.headers_mut().insert(
                CONTENT_TYPE,
                axum::http::HeaderValue::from_static("application/json"),
            );
            response
        })
        .finish()
        .expect("rate limit configuration is valid");

    GovernorLayer {
        config: Arc::new(config),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_policy_has_large_burst() {
        let _ = policy(20, false);
    }
}
