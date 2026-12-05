use serde::{Deserialize, Serialize};

use crate::config::{DropboxConfig, S3Config, StorageKind};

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
}
