//! `mydal` CLI entrypoint.

mod auth;
mod cli;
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

    if matches!(dispatch.action, StorageAction::Auth) {
        return auth::run_dropbox_auth_command(dispatch).await;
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
            let summary = ops::upload_file(&op, local, remote).await?;
            println!(
                "Uploaded {} bytes: {} -> {}:{}",
                summary.bytes,
                summary.local_path.display(),
                dispatch.name,
                summary.remote_path
            );
            Ok(())
        }
        StorageAction::Download {
            remote,
            local,
            force,
        } => {
            let summary = ops::download_file(&op, remote, local, *force).await?;
            println!(
                "Downloaded {} bytes: {}:{} -> {}",
                summary.bytes,
                dispatch.name,
                summary.remote_path,
                summary.local_path.display()
            );
            Ok(())
        }
        StorageAction::Delete { remote, force } => {
            let deleted = ops::delete_file(&op, remote, *force).await?;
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
        StorageAction::Auth => unreachable!("handled above before operator initialization"),
    }
}
