use std::path::PathBuf;

use thiserror::Error;

use crate::config::ConfigError;
use crate::operator::OperatorError;
use crate::ops::OpsError;

/// Errors returned by [`crate::manager::StorageManager`] operations.
#[derive(Debug, Error)]
pub enum ManagerError {
    #[error(transparent)]
    Config(#[from] ConfigError),

    #[error(transparent)]
    Operator(#[from] OperatorError),

    #[error(transparent)]
    Ops(#[from] OpsError),

    #[error("unknown storage '{name}'")]
    UnknownStorage { name: String },

    #[error("storage '{name}' already exists in '{existing_path}'")]
    DuplicateStorage {
        name: String,
        existing_path: PathBuf,
    },

    #[error("storage '{name}' is not a Dropbox backend")]
    NotDropbox { name: String },

    #[error("config directory '{path}' is read-only")]
    ReadOnlyConfigDir { path: PathBuf },

    #[error("storage '{name}' comes from '{source_path}' outside the managed config directory")]
    ConfigOutsideManagedDir { name: String, source_path: PathBuf },

    #[error("internal storage registry lock was poisoned")]
    LockPoisoned,
}
