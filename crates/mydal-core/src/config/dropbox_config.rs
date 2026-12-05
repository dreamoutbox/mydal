use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::ConfigError;

/// Configuration for a Dropbox storage backend using OAuth refresh tokens.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DropboxConfig {
    pub app_key: String,
    pub app_secret: String,
    pub refresh_token: String,
}

impl DropboxConfig {
    /// Validates that required Dropbox app credentials (`app_key` and
    /// `app_secret`) are non-empty.
    ///
    /// `refresh_token` may be blank prior to completing the OAuth authorization
    /// flow.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidField`] if `app_key` or `app_secret` is
    /// blank.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.app_key.trim().is_empty() {
            return Err(ConfigError::InvalidField {
                field: "app_key",
                reason: "must not be empty",
            });
        }
        if self.app_secret.trim().is_empty() {
            return Err(ConfigError::InvalidField {
                field: "app_secret",
                reason: "must not be empty",
            });
        }
        Ok(())
    }
}

impl fmt::Debug for DropboxConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DropboxConfig")
            .field("app_key", &self.app_key)
            .field("app_secret", &"[REDACTED]")
            .field("refresh_token", &"[REDACTED]")
            .finish()
    }
}
