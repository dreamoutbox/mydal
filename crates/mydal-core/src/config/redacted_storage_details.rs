use serde::Serialize;

use crate::config::StorageConfig;

/// Non-secret backend details safe to display in UIs, logs, and API responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RedactedStorageDetails {
    S3 {
        bucket: String,
        region: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        endpoint: Option<String>,
        access_key_id: String,
        has_secret_access_key: bool,
    },
    Dropbox {
        app_key: String,
        has_app_secret: bool,
        has_refresh_token: bool,
    },
}

impl RedactedStorageDetails {
    /// Builds a secret-free summary of `config`.
    #[must_use]
    pub fn from_config(config: &StorageConfig) -> Self {
        match config {
            StorageConfig::S3(s3) => Self::S3 {
                bucket: s3.bucket.clone(),
                region: s3.region.clone(),
                endpoint: s3.endpoint.clone(),
                access_key_id: s3.access_key_id.clone(),
                has_secret_access_key: !s3.secret_access_key.trim().is_empty(),
            },
            StorageConfig::Dropbox(dropbox) => Self::Dropbox {
                app_key: dropbox.app_key.clone(),
                has_app_secret: !dropbox.app_secret.trim().is_empty(),
                has_refresh_token: !dropbox.refresh_token.trim().is_empty(),
            },
        }
    }
}
