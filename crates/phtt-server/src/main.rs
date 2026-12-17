use anyhow::Context;
use phtt_server::{serve, AppState, Config, Db};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

const DB_CONNECTIONS: usize = 8;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    if config.dev_login {
        tracing::warn!("!!! PHTT_DEV_LOGIN=1: anyone who can reach {} can sign in as any name. Local development only. !!!", config.public_url);
    }
    let db = Db::open(&config.database_path, DB_CONNECTIONS)?;
    let listener = TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("binding {}", config.bind))?;
    tracing::info!(
        bind = %config.bind,
        public_url = %config.public_url,
        database = %config.database_path.display(),
        issuer = %config.id_issuer,
        "phtt-server listening"
    );
    let state = AppState::new(config, db)?;
    serve(listener, state, shutdown_signal()).await?;
    tracing::info!("phtt-server stopped");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
    tracing::info!("shutting down");
}
