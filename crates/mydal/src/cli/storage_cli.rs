use clap::Parser;

use crate::cli::StorageAction;

/// Secondary parser invoked after capturing `<storage> <args...>`.
#[derive(Debug, Parser)]
#[command(no_binary_name = false)]
pub struct StorageCli {
    #[command(subcommand)]
    pub action: StorageAction,
}
