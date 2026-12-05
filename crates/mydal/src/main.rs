//! `mydal` CLI entrypoint.

mod auth;
mod cli;
mod connectivity;
mod exit_code;
mod init;

#[cfg(test)]
mod exit_code_test;

use std::env;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{CommandFactory, FromArgMatches};
use mydal_core::config::StorageRegistry;
use mydal_core::operator::build_operator;
use mydal_core::ops;
use tracing_subscriber::EnvFilter;

use crate::cli::{
    Cli, ResolvedDispatch, StorageAction, TopLevelCommand, format_available_storages,
    resolve_dispatch,
};
use crate::exit_code::AppExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    match run().await {
        Ok(()) => AppExitCode::Success.into_process_code(),
        Err(err) => {
            if let Some(clap_err) = err.downcast_ref::<clap::Error>() {
                clap_err.exit();
            }
            eprintln!("Error: {err:#}");
            AppExitCode::from_error(&err).into_process_code()
        }
    }
}

async fn run() -> Result<()> {
    let cwd = env::current_dir().context("failed to determine current working directory")?;
    let mut cmd = Cli::command();
    if let Ok(registry) = StorageRegistry::load(&cwd) {
        let footer = format_available_storages(&registry);
        cmd = cmd.after_help(footer);
    }

    let matches = cmd.get_matches();
    let cli = Cli::from_arg_matches(&matches)?;

    let project_dir = cli.config_dir.unwrap_or(cwd);
    match cli.command {
        TopLevelCommand::Init => init::run_init_wizard(&project_dir).await,
        TopLevelCommand::Storage(raw_args) => {
            let registry = StorageRegistry::load(&project_dir)?;
            let dispatch = resolve_dispatch(&raw_args, &registry)?;
            run_storage_action(&dispatch).await
        }
    }
}

async fn run_storage_action(dispatch: &ResolvedDispatch) -> Result<()> {
    tracing::debug!(
        storage = %dispatch.name,
        source = %dispatch.storage.source_path.display(),
        action = ?dispatch.action,
        "dispatching storage action"
    );

    match &dispatch.action {
        StorageAction::Auth => return auth::run_dropbox_auth_command(dispatch).await,
        StorageAction::Check => {
            return connectivity::check_storage_connectivity(
                &dispatch.name,
                &dispatch.storage.config,
            )
            .await;
        }
        _ => {}
    }

    let op = build_operator(&dispatch.name, &dispatch.storage.config)?;

    match &dispatch.action {
        StorageAction::List { path, recursive } => {
            let entries = ops::list_files(&op, path, *recursive).await?;
            for entry in entries {
                println!("{entry}");
            }
            Ok(())
        }
        StorageAction::Upload { local, remote } => {
            let summaries = ops::upload_path(&op, local, remote).await?;
            if summaries.is_empty() {
                println!("No files found to upload in '{}'.", local.display());
                return Ok(());
            }

            let mut total_bytes: u64 = 0;
            for summary in &summaries {
                total_bytes += summary.bytes;
                println!(
                    "Uploaded {} bytes: {} -> {}:{}",
                    summary.bytes,
                    summary.local_path.display(),
                    dispatch.name,
                    summary.remote_path
                );
            }

            if local.is_dir() {
                println!(
                    "Uploaded {} file(s) ({total_bytes} bytes total) from '{}' -> '{}:{}'.",
                    summaries.len(),
                    local.display(),
                    dispatch.name,
                    remote.trim_matches('/')
                );
            }
            Ok(())
        }
        StorageAction::Download {
            remote,
            local,
            force,
        } => {
            let summaries = ops::download_path(&op, remote, local, *force).await?;
            if summaries.is_empty() {
                println!(
                    "No files found to download from '{}:{}'.",
                    dispatch.name,
                    remote.trim_start_matches('/')
                );
                return Ok(());
            }

            let mut total_bytes: u64 = 0;
            for summary in &summaries {
                total_bytes += summary.bytes;
                println!(
                    "Downloaded {} bytes: {}:{} -> {}",
                    summary.bytes,
                    dispatch.name,
                    summary.remote_path,
                    summary.local_path.display()
                );
            }

            if remote.ends_with('/') || summaries.len() > 1 {
                println!(
                    "Downloaded {} file(s) ({total_bytes} bytes total) from '{}:{}' -> '{}'.",
                    summaries.len(),
                    dispatch.name,
                    remote.trim_start_matches('/'),
                    local.display()
                );
            }
            Ok(())
        }
        StorageAction::Delete { remote, force } => {
            let deleted = ops::delete_path(&op, remote, *force).await?;
            if deleted {
                println!(
                    "Deleted {}:{}",
                    dispatch.name,
                    remote.trim_start_matches('/')
                );
            } else {
                println!(
                    "Skipped {}:{} (not found)",
                    dispatch.name,
                    remote.trim_start_matches('/')
                );
            }
            Ok(())
        }
        StorageAction::Auth | StorageAction::Check => {
            unreachable!("handled above before operator initialization")
        }
    }
}
