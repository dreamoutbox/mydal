//! `mydal` CLI entrypoint.

mod cli;

use std::env;

use anyhow::{Context, Result, bail};
use clap::{CommandFactory, FromArgMatches};
use mydal_core::config::StorageRegistry;
use tracing_subscriber::EnvFilter;

use crate::cli::{
    Cli, ResolvedDispatch, TopLevelCommand, format_available_storages, resolve_dispatch,
};

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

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
        TopLevelCommand::Init => {
            bail!("'mydal init' is not implemented yet");
        }
        TopLevelCommand::Storage(raw_args) => {
            let registry = StorageRegistry::load(&project_dir)?;
            let dispatch = match resolve_dispatch(&raw_args, &registry) {
                Ok(dispatch) => dispatch,
                Err(err) => {
                    if let Some(clap_err) = err.downcast_ref::<clap::Error>() {
                        clap_err.exit();
                    }
                    return Err(err);
                }
            };
            run_storage_action(&dispatch)
        }
    }
}

fn run_storage_action(dispatch: &ResolvedDispatch) -> Result<()> {
    tracing::debug!(
        storage = %dispatch.name,
        source = %dispatch.storage.source_path.display(),
        action = ?dispatch.action,
        "dispatching storage action"
    );
    bail!(
        "action '{:?}' on storage '{}' is not implemented yet",
        dispatch.action,
        dispatch.name
    )
}
