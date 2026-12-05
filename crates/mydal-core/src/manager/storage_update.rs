use crate::config::{ConfigError, DropboxConfig, S3Config, StorageConfig};

/// Partial update payload for an existing storage entry.
///
/// Optional secret fields (`None` or blank) keep the existing stored secret
/// when the backend kind stays the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageUpdate {
    S3 {
        bucket: String,
        region: String,
        endpoint: Option<String>,
        access_key_id: String,
        secret_access_key: Option<String>,
    },
    Dropbox {
        app_key: String,
        app_secret: Option<String>,
        refresh_token: Option<String>,
    },
}

impl StorageUpdate {
    /// Merges this update with `existing` to produce a validated
    /// [`StorageConfig`], preserving unchanged secrets when optional secret
    /// fields are omitted or blank.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidField`] if required fields remain empty.
    pub fn apply_to(&self, existing: &StorageConfig) -> Result<StorageConfig, ConfigError> {
        let merged = match self {
            Self::S3 {
                bucket,
                region,
                endpoint,
                access_key_id,
                secret_access_key,
            } => {
                let existing_secret = match existing {
                    StorageConfig::S3(prev) => Some(prev.secret_access_key.as_str()),
                    StorageConfig::Dropbox(_) => None,
                };
                let resolved_secret = resolve_secret(secret_access_key.as_deref(), existing_secret);
                let normalized_endpoint = endpoint
                    .as_deref()
                    .map(str::trim)
                    .filter(|val| !val.is_empty())
                    .map(str::to_owned);

                StorageConfig::S3(S3Config {
                    bucket: bucket.trim().to_owned(),
                    region: region.trim().to_owned(),
                    access_key_id: access_key_id.trim().to_owned(),
                    secret_access_key: resolved_secret,
                    endpoint: normalized_endpoint,
                })
            }
            Self::Dropbox {
                app_key,
                app_secret,
                refresh_token,
            } => {
                let (existing_secret, existing_token) = match existing {
                    StorageConfig::Dropbox(prev) => (
                        Some(prev.app_secret.as_str()),
                        Some(prev.refresh_token.as_str()),
                    ),
                    StorageConfig::S3(_) => (None, None),
                };

                StorageConfig::Dropbox(DropboxConfig {
                    app_key: app_key.trim().to_owned(),
                    app_secret: resolve_secret(app_secret.as_deref(), existing_secret),
                    refresh_token: resolve_secret(refresh_token.as_deref(), existing_token),
                })
            }
        };

        merged.validate()?;
        Ok(merged)
    }
}

fn resolve_secret(updated: Option<&str>, existing: Option<&str>) -> String {
    if let Some(val) = updated {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    existing.unwrap_or_default().to_owned()
}
