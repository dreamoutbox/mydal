//! Command-line argument parsing and dynamic storage routing.

mod args;
mod dispatch;
mod resolved_dispatch;
mod storage_action;
mod storage_cli;
mod top_level_command;

#[cfg(test)]
mod dispatch_test;

pub use args::Cli;
pub use dispatch::{format_available_storages, resolve_dispatch};
pub use resolved_dispatch::ResolvedDispatch;
pub use storage_action::StorageAction;
pub use storage_cli::StorageCli;
pub use top_level_command::TopLevelCommand;
