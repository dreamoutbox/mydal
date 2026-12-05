use std::path::PathBuf;

use clap::Parser;

use crate::cli::TopLevelCommand;

/// Top-level `mydal` CLI arguments.
#[derive(Debug, Parser)]
#[command(
    name = "mydal",
    version,
    about = "OpenDAL wrapper CLI to manage files across configured storages"
)]
pub struct Cli {
    /// Directory to scan for project `mydal*.toml` files (defaults to current directory).
    #[arg(long, global = true, value_name = "DIR")]
    pub config_dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: TopLevelCommand,
}
