//! CLI / env config, tracing init, Axum server on 127.0.0.1:8787.

use std::sync::Arc;

use engine_rs::config::Config;
use engine_rs::routes::app;
use engine_rs::state::AppState;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    let config = Config::from_env();
    let addr = format!("{}:{}", config.host, config.port);
    let state = AppState::load(config)?;
    let router = app(Arc::clone(&state));
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("sero engine-rs listening on http://{addr}");
    axum::serve(listener, router).await?;
    Ok(())
}
