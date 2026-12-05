use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::{ConfigError, StorageConfig, StorageName};

/// Parsed representation of a single `mydal*.toml` configuration file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigFile {
    #[serde(default)]
    pub storage: BTreeMap<StorageName, StorageConfig>,
}

impl ConfigFile {
    /// Parses TOML content attributed to `path` for error reporting.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::ParseToml`] if the TOML is malformed, contains
    /// unknown fields, misses required keys, or uses an invalid storage name.
    pub fn parse_str(content: &str, path: &Path) -> Result<Self, ConfigError> {
        toml::from_str(content).map_err(|source| ConfigError::ParseToml {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Reads and parses a TOML configuration file from disk.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::ReadFile`] if reading fails or
    /// [`ConfigError::ParseToml`] if parsing fails.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let content = fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse_str(&content, path)
    }
}
