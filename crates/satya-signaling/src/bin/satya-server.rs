//! Binary entrypoint for the Satya WebRTC Signaling & Apache Iggy Event Streaming Server.
#![deny(missing_docs)]

use satya_signaling::{SignalingAppState, build_router};
use satya_storage::{AiGmConfig, StorageConfig};
use std::net::SocketAddr;
use std::path::PathBuf;
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    satya_signaling::tls::install_pqc_crypto_provider();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,satya_signaling=debug,satya_storage=debug".into()),
        )
        .init();

    let repo_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let data_base_dir = std::env::var("SATYA_DATA_DIR")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_dir.clone());
    let storage_config_path = std::env::var("SATYA_STORAGE_CONFIG")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_dir.join("config").join("storage.toml"));
    let ai_config_path = repo_dir.join("config").join("ai.toml");
    let mut storage_cfg = if storage_config_path.exists() {
        StorageConfig::load_from_file(&storage_config_path)?
    } else {
        StorageConfig::default()
    };
    if ai_config_path.exists() {
        storage_cfg.ai_gm = AiGmConfig::load_from_file(&ai_config_path)?;
    }

    let tls_paths = satya_signaling::tls::resolve_tls_paths_from_env()?;
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3000);
    let host_ip: std::net::IpAddr = std::env::var("SATYA_HOST")
        .or_else(|_| std::env::var("HOST"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    let addr = SocketAddr::new(host_ip, port);

    let tls_bundle = if let Some(paths) = tls_paths.as_ref() {
        Some(satya_signaling::tls::build_tls_acceptor_bundle(paths)?)
    } else {
        None
    };

    let mut state = SignalingAppState::new(storage_cfg, &data_base_dir).await?;
    if let Some(bundle) = tls_bundle.as_ref()
        && let Some(mut_state) = std::sync::Arc::get_mut(&mut state)
    {
        mut_state.tls_enabled = true;
        mut_state
            .ai_client
            .set_signaling_tls_hint(port, bundle.leaf_cert_der_b64.clone());
    }
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;

    if let Some(bundle) = tls_bundle {
        info!("Satya WebRTC & Apache Iggy Event Server listening on https://{addr}");
        satya_signaling::tls::serve_https(listener, app, bundle.acceptor).await?;
    } else {
        info!("Satya WebRTC & Apache Iggy Event Server listening on http://{addr}");
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await?;
    }
    Ok(())
}
