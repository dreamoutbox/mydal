//! `mydal-web` HTTP server entrypoint.

use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Parser;
use mydal_core::manager::{StorageManager, StorageManagerOptions};
use mydal_web::app_state::AppState;
use mydal_web::config::{WebCliArgs, WebConfig};
use mydal_web::routes::build_router;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let cli = WebCliArgs::parse();
    let config = WebConfig::from_env_and_args(&cli)?;

    let manager = StorageManager::load(StorageManagerOptions {
        config_dir: config.config_dir.clone(),
        include_global: config.use_global_config,
        global_dir: None,
    })
    .with_context(|| {
        format!(
            "failed to load storages from config directory '{}'",
            config.config_dir.display()
        )
    })?;

    let listen_addr = config.listen_addr;
    let storage_count = manager.list_storages().map(|list| list.len()).unwrap_or(0);
    let writable = manager.is_config_dir_writable();

    tracing::info!(
        %listen_addr,
        config_dir = %config.config_dir.display(),
        storage_count,
        config_writable = writable,
        "starting mydal-web"
    );

    let state = AppState::new(manager, config);
    let router = build_router(state);
    let listener = TcpListener::bind(listen_addr)
        .await
        .with_context(|| format!("failed to bind {listen_addr}"))?;

    topcoat::serve(listener, router)
        .await
        .context("HTTP server exited with error")?;
    Ok(())
}
