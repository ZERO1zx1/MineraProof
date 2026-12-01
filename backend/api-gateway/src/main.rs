use std::env;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use mineraproof_api_gateway::{ApiConfig, AppState, LotRecord, app, run_notification_worker};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let max_connections =
        database_max_connections(env::var("DATABASE_MAX_CONNECTIONS").ok().as_deref())?;
    let bind = env::var("API_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_owned());
    let allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|origin| !origin.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|origins| !origins.is_empty())
        .unwrap_or_else(|| ApiConfig::default().allowed_origins);
    let config = ApiConfig {
        demo_mode: env::var("APP_MODE").unwrap_or_else(|_| "production".to_owned()) == "demo",
        trust_proxy_headers: env::var("TRUST_PROXY_HEADERS")
            .is_ok_and(|value| value.eq_ignore_ascii_case("true")),
        allowed_origins,
        jwt_public_key_pem: read_pem_env(
            "JWT_ED25519_PUBLIC_KEY_PEM",
            "JWT_ED25519_PUBLIC_KEY_PEM_B64",
        )?,
        jwt_private_key_pem: read_pem_env(
            "JWT_ED25519_PRIVATE_KEY_PEM",
            "JWT_ED25519_PRIVATE_KEY_PEM_B64",
        )?,
        jwt_issuer: env::var("JWT_ISSUER").unwrap_or_else(|_| "mineraproof".to_owned()),
        jwt_audience: env::var("JWT_AUDIENCE").unwrap_or_else(|_| "mineraproof-clients".to_owned()),
        kms_kek: env::var("KMS_KEK_SECRET")
            .ok()
            .map(|value| decode_32_byte_secret(&value))
            .transpose()?,
        bootstrap_token: env::var("BOOTSTRAP_TOKEN").ok(),
        otp_pepper: env::var("OTP_PEPPER").ok(),
        turnstile_secret: env::var("TURNSTILE_SECRET_KEY").ok(),
        resend_api_key: env::var("RESEND_API_KEY").ok(),
        resend_from: env::var("RESEND_FROM").ok(),
        sendsms_api_key: env::var("SENDSMS_MN_API_KEY")
            .or_else(|_| env::var("SENDSMS_API_KEY"))
            .ok(),
        sendsms_token: env::var("SENDSMS_MN_TOKEN")
            .or_else(|_| env::var("SENDSMS_TOKEN"))
            .ok(),
        ai_assistant_url: env::var("AI_ASSISTANT_URL").ok(),
        doc_parser_url: env::var("DOC_PARSER_URL").ok(),
    };
    if !config.demo_mode && config.jwt_public_key_pem.is_none() {
        anyhow::bail!("JWT_ED25519_PUBLIC_KEY_PEM is required when APP_MODE is not demo");
    }
    if !config.demo_mode && config.kms_kek.is_none() {
        anyhow::bail!("KMS_KEK_SECRET is required when APP_MODE is not demo");
    }
    if !config.demo_mode && config.jwt_private_key_pem.is_none() {
        anyhow::bail!("JWT_ED25519_PRIVATE_KEY_PEM is required when APP_MODE is not demo");
    }
    if !config.demo_mode && config.otp_pepper.is_none() {
        anyhow::bail!("OTP_PEPPER is required when APP_MODE is not demo");
    }
    if !config.demo_mode && config.turnstile_secret.is_none() {
        anyhow::bail!("TURNSTILE_SECRET_KEY is required when APP_MODE is not demo");
    }
    let (state, notification_worker) = if config.demo_mode {
        if env::var("DATABASE_URL").is_ok_and(|url| !url.trim().is_empty()) {
            anyhow::bail!("APP_MODE=demo requires an isolated in-memory store; unset DATABASE_URL");
        }
        let state = AppState::new(config);
        let voided = env::var("MINERAPROOF_DEMO_VOIDED").is_ok_and(|value| value == "1");
        state.seed_demo_report_history(demo_lot(), voided).await;
        let mut withdrawn = demo_lot();
        withdrawn.id = Uuid::from_u128(0x018f84dc_aaaa_7bbb_8ccc_000000000002);
        withdrawn.lot_code = "MN-CU-2026-0002".to_owned();
        withdrawn.mv_license = "MV-000002".to_owned();
        state.seed_demo_report_history(withdrawn, true).await;
        tracing::info!("Using an isolated in-memory store with a synthetic passport");
        (state, None)
    } else if let Ok(database_url) = env::var("DATABASE_URL") {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(&database_url)
            .await?;
        sqlx::migrate!("../database/migrations").run(&pool).await?;
        let worker_pool = pool.clone();
        let worker_config = config.clone();
        (
            AppState::with_postgres(config, pool),
            Some((worker_pool, worker_config)),
        )
    } else {
        anyhow::bail!("DATABASE_URL is required when APP_MODE is not demo");
    };
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    let worker = notification_worker
        .map(|(pool, config)| tokio::spawn(run_notification_worker(pool, config)));
    tracing::info!(%bind, max_connections, "MineraProof API listening");
    let result = axum::serve(
        listener,
        app(state).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await;
    if let Some(worker) = worker {
        worker.abort();
        let _ = worker.await;
    }
    result?;
    Ok(())
}

fn database_max_connections(value: Option<&str>) -> anyhow::Result<u32> {
    match value {
        None => Ok(20),
        Some(value) => value
            .parse()
            .ok()
            .filter(|n| (1..=100).contains(n))
            .ok_or_else(|| {
                anyhow::anyhow!("DATABASE_MAX_CONNECTIONS must be an integer from 1 to 100")
            }),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "Could not listen for interrupt");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut channel) => {
                channel.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "Could not listen for termination");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    tracing::info!("Shutting down; draining in-flight HTTP requests");
}

fn demo_lot() -> LotRecord {
    LotRecord {
        id: Uuid::from_u128(0x018f84dc_aaaa_7bbb_8ccc_000000000001),
        lot_code: "MN-CU-2026-0001".to_owned(),
        org_id: "demo-mine".to_owned(),
        mv_license: "MV-000001".to_owned(),
        net_weight_t: "22.350".to_owned(),
        concession_geojson: json!({
            "type": "Polygon",
            "coordinates": [[[104.0,43.0],[104.12,43.0],[104.12,43.09],[104.0,43.09],[104.0,43.0]]]
        }),
        seal_uid_ntag424: None,
        latest_revision: 1,
        effective_revision: 0,
        status: "DRAFT".to_owned(),
        curr_hash: "0".repeat(64),
        lab_pdf_sha256: None,
        irec_cert_id: None,
        anchor_tx_hash: None,
        driver_user_id: None,
        driver_full_name: None,
        vehicle_plate: None,
        commercial_price_enc: None,
        completed_milestones: 0,
        total_milestones: 5,
        is_synthetic: true,
    }
}

fn decode_32_byte_secret(value: &str) -> anyhow::Result<[u8; 32]> {
    let bytes = if let Ok(bytes) = hex::decode(value) {
        bytes
    } else {
        STANDARD.decode(value)?
    };
    bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("KMS_KEK_SECRET must decode to exactly 32 bytes"))
}

fn read_pem_env(plain_name: &str, base64_name: &str) -> anyhow::Result<Option<String>> {
    if let Ok(value) = env::var(plain_name)
        && !value.trim().is_empty()
    {
        return Ok(Some(value));
    }
    let Ok(encoded) = env::var(base64_name) else {
        return Ok(None);
    };
    if encoded.trim().is_empty() {
        return Ok(None);
    }
    let bytes = STANDARD
        .decode(encoded.trim())
        .map_err(|_| anyhow::anyhow!("{base64_name} is not valid base64"))?;
    let pem = String::from_utf8(bytes)
        .map_err(|_| anyhow::anyhow!("{base64_name} does not contain UTF-8 PEM"))?;
    Ok(Some(pem))
}

#[cfg(test)]
mod tests {
    use super::database_max_connections;

    #[test]
    fn database_pool_budget_has_bounded_defaults() {
        assert_eq!(database_max_connections(None).unwrap(), 20);
        assert_eq!(database_max_connections(Some("1")).unwrap(), 1);
        assert_eq!(database_max_connections(Some("100")).unwrap(), 100);
        for invalid in ["0", "101", "abc", ""] {
            assert!(database_max_connections(Some(invalid)).is_err());
        }
    }
}
