use mineraproof_backend::{build_router, build_state, config::Config};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::signal;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,mineraproof_backend=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer().json())
        .init();

    let cfg = Config::from_env().map_err(|e| anyhow::anyhow!(e))?;
    let bind_addr: SocketAddr = cfg
        .bind_addr
        .parse()
        .map_err(|e| anyhow::anyhow!("invalid BIND_ADDR: {e}"))?;
    let local = cfg.is_local();
    let tls = cfg.tls_cert_path.clone().zip(cfg.tls_key_path.clone());

    let metrics_handle = if cfg.metrics_enabled {
        mineraproof_backend::routes::ops::install_metrics()
    } else {
        None
    };

    let state = build_state(cfg).await?;
    let app = build_router(state.clone());

    if metrics_handle.is_some() {
        let metrics_addr: SocketAddr = state
            .cfg
            .metrics_addr
            .parse()
            .map_err(|e| anyhow::anyhow!("invalid METRICS_ADDR: {e}"))?;
        let metrics_app = mineraproof_backend::routes::ops::metrics_router();
        tokio::spawn(async move {
            match tokio::net::TcpListener::bind(metrics_addr).await {
                Ok(listener) => {
                    tracing::info!(%metrics_addr, "Prometheus metrics listening on loopback");
                    if let Err(err) = axum::serve(listener, metrics_app).await {
                        tracing::error!(error = %err, "metrics server stopped");
                    }
                }
                Err(err) => {
                    tracing::error!(error = %err, %metrics_addr, "failed to bind metrics listener");
                }
            }
        });
    }

    // Maintenance loop: lazily expire PENDING challenges. It never touches the
    // audit chain and cannot fail the server.
    {
        let state = state.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(30));
            loop {
                ticker.tick().await;
                if let Err(err) =
                    mineraproof_backend::services::auth_broker::expire_overdue(&state).await
                {
                    tracing::warn!(error = %err, "challenge maintenance failed");
                }
            }
        });
    }

    match (tls, metrics_handle) {
        (Some((cert, key)), _) => {
            let server_config = load_tls13_config(&cert, &key)?;
            let rustls_config =
                axum_server::tls_rustls::RustlsConfig::from_config(Arc::new(server_config));
            let handle = axum_server::Handle::new();
            let shutdown_handle = handle.clone();
            tokio::spawn(async move {
                shutdown_signal().await;
                tracing::info!("graceful shutdown requested");
                shutdown_handle.graceful_shutdown(Some(Duration::from_secs(10)));
            });

            tracing::info!(%bind_addr, local, tls = true, "mineraproof-backend listening (TLS 1.3 only)");
            axum_server::bind_rustls(bind_addr, rustls_config)
                .handle(handle)
                .serve(app.into_make_service_with_connect_info::<SocketAddr>())
                .await?;
        }
        (None, _) => {
            if !local {
                // Fail-closed startup is enforced by Config in production; this
                // branch is only reachable with APP_ENV=local / test.
                tracing::warn!(
                    %bind_addr,
                    "plain HTTP mode: intended only for local development on the loopback interface"
                );
            } else {
                tracing::info!(%bind_addr, local, tls = false, "mineraproof-backend listening");
            }

            let listener = tokio::net::TcpListener::bind(bind_addr).await?;
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        }
    }

    Ok(())
}

fn load_tls13_config(cert_path: &str, key_path: &str) -> anyhow::Result<rustls::ServerConfig> {
    let certs = rustls_pemfile::certs(&mut std::io::BufReader::new(std::fs::File::open(
        cert_path,
    )?))
    .collect::<Result<Vec<_>, _>>()?;
    let key =
        rustls_pemfile::private_key(&mut std::io::BufReader::new(std::fs::File::open(key_path)?))?
            .ok_or_else(|| anyhow::anyhow!("TLS key file contains no private key"))?;

    let config = rustls::ServerConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    Ok(config)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
