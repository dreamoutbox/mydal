use std::fmt;
use std::str::FromStr;

use serde::de;
use serde::{Deserialize, Deserializer, Serialize};

use crate::config::ConfigError;

/// Top-level CLI subcommands that cannot be used as storage names.
const RESERVED_NAMES: &[&str] = &["init", "help"];

/// Validated storage identifier matching `[a-z0-9_-]+` and excluding reserved
/// top-level CLI subcommands.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct StorageName(String);

impl StorageName {
    /// Validates and constructs a new [`StorageName`].
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidStorageName`] if `name` is empty, contains
    /// characters outside `[a-z0-9_-]`, or collides with a reserved command name.
    pub fn new(name: impl Into<String>) -> Result<Self, ConfigError> {
        let name = name.into();
        validate_storage_name(&name)?;
        Ok(Self(name))
    }

    /// Returns the storage name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for StorageName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StorageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for StorageName {
    type Err = ConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl<'de> Deserialize<'de> for StorageName {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::new(raw).map_err(de::Error::custom)
    }
}

fn validate_storage_name(name: &str) -> Result<(), ConfigError> {
    if name.is_empty() {
        return Err(ConfigError::InvalidStorageName {
            name: name.to_owned(),
            reason: "name must not be empty",
        });
    }

    if RESERVED_NAMES.contains(&name) {
        return Err(ConfigError::InvalidStorageName {
            name: name.to_owned(),
            reason: "name is reserved by a built-in command",
        });
    }

    let all_valid_chars = name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');

    if !all_valid_chars {
        return Err(ConfigError::InvalidStorageName {
            name: name.to_owned(),
            reason: "name must contain only lowercase ASCII letters, digits, '-' or '_'",
        });
    }

    Ok(())
}
