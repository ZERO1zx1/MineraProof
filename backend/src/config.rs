use std::env;

/// Fully validated runtime configuration.
///
/// The loader is deliberately fail-closed: any missing, malformed or obviously
/// weak secret aborts startup before the database pool is created. There are no
/// fallback secrets in production mode.
#[derive(Clone, Debug)]
pub struct Config {
    pub app_env: String,
    pub bind_addr: String,
    pub database_url: String,
    pub kms_kek_secret: [u8; 32],
    pub jwt_ed25519_private_key: [u8; 32],
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub access_token_ttl_secs: i64,
    pub refresh_ttl_days: i64,
    pub challenge_ttl_secs: i64,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub cors_allowed_origins: Vec<String>,
    pub rate_limit_enabled: bool,
    pub metrics_enabled: bool,
    /// Loopback-only Prometheus listener. It is deliberately separate from the
    /// LAN API socket so scrape data never leaves the host.
    pub metrics_addr: String,
    pub max_sync_batch: usize,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "local".to_string());
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

        let database_url = required("DATABASE_URL")?;
        if !(database_url.starts_with("postgres://") || database_url.starts_with("postgresql://")) {
            return Err("DATABASE_URL must be a postgres:// or postgresql:// URL".into());
        }

        let kms_hex = required("KMS_KEK_SECRET")?;
        let jwt_hex = required("JWT_ED25519_PRIVATE_KEY")?;

        let kms_kek_secret = parse_32_hex(&kms_hex, "KMS_KEK_SECRET")?;
        let jwt_ed25519_private_key = parse_32_hex(&jwt_hex, "JWT_ED25519_PRIVATE_KEY")?;

        if is_weak(&kms_kek_secret) {
            return Err("KMS_KEK_SECRET is weak (uniform/zero bytes); fail-closed startup".into());
        }
        if is_weak(&jwt_ed25519_private_key) {
            return Err(
                "JWT_ED25519_PRIVATE_KEY is weak (uniform/zero bytes); fail-closed startup".into(),
            );
        }
        if kms_kek_secret == jwt_ed25519_private_key {
            return Err(
                "KMS_KEK_SECRET and JWT_ED25519_PRIVATE_KEY must be independent keys; fail-closed startup"
                    .into(),
            );
        }

        let tls_cert_path = non_empty("TLS_CERT_PATH");
        let tls_key_path = non_empty("TLS_KEY_PATH");
        match (&tls_cert_path, &tls_key_path) {
            (Some(_), None) | (None, Some(_)) => {
                return Err("TLS_CERT_PATH and TLS_KEY_PATH must be set together".into())
            }
            _ => {}
        }

        let requires_tls = app_env != "local" && app_env != "test";
        if requires_tls {
            if tls_cert_path.is_none() {
                return Err(
                    "non-local APP_ENV requires TLS_CERT_PATH/TLS_KEY_PATH (TLS 1.3); fail-closed startup"
                        .into(),
                );
            }
            if bind_addr.starts_with("127.") || bind_addr.starts_with("localhost") {
                // Not fatal: some operators front the binary with a local reverse
                // proxy.
            }
        }

        let access_token_ttl_secs = parse_i64("ACCESS_TOKEN_TTL_SECS", 900, 60, 3600)?;
        let refresh_ttl_days = parse_i64("REFRESH_TTL_DAYS", 30, 1, 365)?;
        let challenge_ttl_secs = parse_i64("CHALLENGE_TTL_SECS", 60, 30, 300)?;
        let max_sync_batch = parse_i64("MAX_SYNC_BATCH", 50, 1, 50)? as usize;

        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        let is_test = app_env == "test";
        let rate_limit_enabled = !is_test
            && env::var("RATE_LIMIT_ENABLED")
                .map(|v| !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "no"))
                .unwrap_or(true);
        let metrics_enabled = env::var("METRICS_ENABLED")
            .map(|v| !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "no"))
            .unwrap_or(true);
        let metrics_addr =
            env::var("METRICS_ADDR").unwrap_or_else(|_| "127.0.0.1:9101".to_string());

        Ok(Self {
            app_env,
            bind_addr,
            database_url,
            kms_kek_secret,
            jwt_ed25519_private_key,
            jwt_issuer: env::var("JWT_ISSUER").unwrap_or_else(|_| "mineraproof".to_string()),
            jwt_audience: env::var("JWT_AUDIENCE")
                .unwrap_or_else(|_| "mineraproof-clients".to_string()),
            access_token_ttl_secs,
            refresh_ttl_days,
            challenge_ttl_secs,
            tls_cert_path,
            tls_key_path,
            cors_allowed_origins,
            rate_limit_enabled,
            metrics_enabled,
            metrics_addr,
            max_sync_batch,
        })
    }

    pub fn is_local(&self) -> bool {
        self.app_env == "local"
    }

    pub fn is_production(&self) -> bool {
        self.app_env == "production"
    }

    pub fn is_test(&self) -> bool {
        self.app_env == "test"
    }

    /// Deterministic config used by integration tests. Secrets are generated by
    /// the caller so tests never share the production example values.
    pub fn for_test(
        database_url: impl Into<String>,
        kms_kek_secret: [u8; 32],
        jwt_seed: [u8; 32],
    ) -> Self {
        Self {
            app_env: "test".to_string(),
            bind_addr: "127.0.0.1:0".to_string(),
            database_url: database_url.into(),
            kms_kek_secret,
            jwt_ed25519_private_key: jwt_seed,
            jwt_issuer: "mineraproof-test".to_string(),
            jwt_audience: "mineraproof-test-clients".to_string(),
            access_token_ttl_secs: 900,
            refresh_ttl_days: 30,
            challenge_ttl_secs: 60,
            tls_cert_path: None,
            tls_key_path: None,
            cors_allowed_origins: Vec::new(),
            rate_limit_enabled: false,
            metrics_enabled: false,
            metrics_addr: "127.0.0.1:9101".to_string(),
            max_sync_batch: 50,
        }
    }
}

fn required(key: &str) -> Result<String, String> {
    env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("{key} is required; fail-closed startup"))
}

fn non_empty(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn parse_32_hex(hex_str: &str, key: &str) -> Result<[u8; 32], String> {
    let bytes = hex::decode(hex_str.trim()).map_err(|e| format!("{key} invalid hex: {e}"))?;
    bytes
        .try_into()
        .map_err(|_| format!("{key} must be exactly 32 bytes (64 hex chars)"))
}

fn parse_i64(key: &str, default: i64, min: i64, max: i64) -> Result<i64, String> {
    let value = match env::var(key) {
        Ok(v) if !v.trim().is_empty() => v
            .trim()
            .parse::<i64>()
            .map_err(|_| format!("{key} must be an integer"))?,
        _ => default,
    };
    if !(min..=max).contains(&value) {
        return Err(format!("{key} must be between {min} and {max}"));
    }
    Ok(value)
}

fn is_weak(bytes: &[u8; 32]) -> bool {
    let all_same = bytes.windows(2).all(|w| w[0] == w[1]);
    let all_zero = bytes.iter().all(|b| *b == 0);
    all_same || all_zero
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_keys_are_rejected_by_predicate() {
        assert!(is_weak(&[0u8; 32]));
        assert!(is_weak(&[0xffu8; 32]));
        let mut mixed = [0u8; 32];
        mixed[0] = 1;
        assert!(!is_weak(&mixed));
    }
}
