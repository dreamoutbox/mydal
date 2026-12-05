//! `mydal` CLI entrypoint.

use anyhow::Result;
use mydal_core::APP_NAME;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    tracing::debug!(app = APP_NAME, "initialized");
    Ok(())
}
