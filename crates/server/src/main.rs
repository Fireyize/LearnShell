use learnshell_server::{config::Config, db, pairing};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = Config::from_env()?;
    let db = db::open(&config.data_dir).await.map_err(|error| {
        format!(
            "can't open the database in {}: {error}. The server must be able to write there.",
            config.data_dir.display()
        )
    })?;
    let listener = TcpListener::bind(config.addr).await?;
    tracing::info!(
        addr = %config.addr,
        data = %config.data_dir.display(),
        key = if config.access_key.is_some() { "required" } else { "off, local only" },
        version = learnshell_core::VERSION,
        "LearnShell server listening"
    );

    // A server without a key only listens on this computer, so it has nothing to pair.
    let pairing_code = config.access_key.as_ref().map(|_| pairing::Code::new());
    if let Some(code) = &pairing_code {
        tracing::info!(
            "Pairing code for a new device: {code}. It works once, for 15 minutes; restart the server for a new one."
        );
    }

    axum::serve(
        listener,
        learnshell_server::app(db.clone(), config.access_key.as_deref(), pairing_code),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    db.close().await;
    Ok(())
}

/// Stops on Ctrl+C, or on SIGTERM when Docker stops the container.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to listen for Ctrl+C");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "failed to listen for SIGTERM"),
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}
