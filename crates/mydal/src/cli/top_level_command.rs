use std::ffi::OsString;

use clap::Subcommand;

/// Built-in commands plus dynamic `<storage>` subcommands.
#[derive(Debug, Subcommand)]
pub enum TopLevelCommand {
    /// Interactively configure a new storage entry.
    Init,

    /// Dynamic storage command (`mydal <storage> <action> ...`).
    #[command(external_subcommand)]
    Storage(Vec<OsString>),
}
