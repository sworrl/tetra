use std::net::SocketAddr;
use tetra_server::admin::parse_admin_verifying_key;
use tetra_server::{build_admin_router, build_router, spawn_tick_loop, AppState, ServerConfig};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = ServerConfig::load_with_env(None);
    let bind_addr = config.bind_addr.clone();
    let admin_ready = match (
        config.admin_bind_addr.as_deref(),
        config.admin_device_id.as_deref(),
        config.admin_pubkey_hex.as_deref(),
    ) {
        (Some(addr), Some(dev), Some(pk))
            if !dev.trim().is_empty() && parse_admin_verifying_key(pk).is_ok() =>
        {
            Some((addr.to_string(), dev.to_string()))
        }
        _ => None,
    };

    let state = AppState::init(config)?;

    tracing::info!(
        "tetra-server starting public listener on {} (seed={}, db={})",
        bind_addr,
        state.seed,
        state.config.db_path
    );

    let _tick_handle = spawn_tick_loop(state.clone());
    let public_app = build_router(state.clone());
    let public_addr: SocketAddr = bind_addr.parse()?;
    let public_listener = TcpListener::bind(public_addr).await?;

    if let Some((admin_bind, admin_dev)) = admin_ready {
        let admin_addr: SocketAddr = admin_bind.parse()?;
        let admin_listener = TcpListener::bind(admin_addr).await?;
        let admin_app = build_admin_router(state);
        tracing::info!(
            "private admin listener bound to {} (device={})",
            admin_addr,
            admin_dev
        );
        tokio::try_join!(
            axum::serve(
                public_listener,
                public_app.into_make_service_with_connect_info::<SocketAddr>()
            ),
            axum::serve(admin_listener, admin_app)
        )?;
    } else {
        tracing::warn!(
            "private admin listener disabled (requires TETRA_ADMIN_BIND, TETRA_ADMIN_DEVICE_ID, valid TETRA_ADMIN_PUBKEY)"
        );
        axum::serve(
            public_listener,
            public_app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await?;
    }
    Ok(())
}
