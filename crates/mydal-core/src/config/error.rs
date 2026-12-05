use std::io;
use std::path::PathBuf;

use thiserror::Error;

/// Errors returned while loading, parsing, or validating configuration files.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid storage name '{name}': {reason}")]
    InvalidStorageName { name: String, reason: &'static str },

    #[error("failed to read config file '{path}': {source}")]
    ReadFile { path: PathBuf, source: io::Error },

    #[error("failed to parse config file '{path}': {source}")]
    ParseToml {
        path: PathBuf,
        source: toml::de::Error,
    },
}
