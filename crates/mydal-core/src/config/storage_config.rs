use serde::{Deserialize, Serialize};

use crate::config::{ConfigError, DropboxConfig, S3Config, StorageKind};

/// Backend-specific configuration tagged by `type = "s3" | "dropbox"`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum StorageConfig {
    S3(S3Config),
    Dropbox(DropboxConfig),
}

impl StorageConfig {
    /// Returns the backend kind for this storage configuration.
    #[must_use]
    pub fn kind(&self) -> StorageKind {
        match self {
            Self::S3(_) => StorageKind::S3,
            Self::Dropbox(_) => StorageKind::Dropbox,
        }
    }

    /// Validates required configuration fields for this storage backend.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidField`] if any required field is blank.
    pub fn validate(&self) -> Result<(), ConfigError> {
        match self {
            Self::S3(s3) => s3.validate(),
            Self::Dropbox(dropbox) => dropbox.validate(),
        }
    }
}
