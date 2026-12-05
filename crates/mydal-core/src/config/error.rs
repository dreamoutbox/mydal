use std::io;
use std::path::PathBuf;

use thiserror::Error;

/// Errors returned while loading, parsing, discovering, or validating config files.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid storage name '{name}': {reason}")]
    InvalidStorageName { name: String, reason: &'static str },

    #[error("invalid config file name '{file_name}': {reason}")]
    InvalidConfigFileName {
        file_name: String,
        reason: &'static str,
    },

    #[error("invalid config field '{field}': {reason}")]
    InvalidField {
        field: &'static str,
        reason: &'static str,
    },

    #[error("failed to read config directory '{path}': {source}")]
    ReadDir { path: PathBuf, source: io::Error },

    #[error("failed to read config file '{path}': {source}")]
    ReadFile { path: PathBuf, source: io::Error },

    #[error("failed to write config file '{path}': {source}")]
    WriteFile { path: PathBuf, source: io::Error },

    #[error("failed to parse config file '{path}': {source}")]
    ParseToml {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error("failed to edit config file '{path}': {source}")]
    EditToml {
        path: PathBuf,
        source: toml_edit::TomlError,
    },

    #[error("duplicate storage '{name}' defined in both '{first_path}' and '{second_path}'")]
    DuplicateStorage {
        name: String,
        first_path: PathBuf,
        second_path: PathBuf,
    },
}
