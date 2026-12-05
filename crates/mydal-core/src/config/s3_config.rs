use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::ConfigError;

/// Configuration for an S3 or S3-compatible (e.g. RustFS) storage backend.
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct S3Config {
    pub bucket: String,
    pub region: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
}

impl S3Config {
    /// Validates that all required S3 fields are non-empty.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidField`] if any required field is blank.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let fields = [
            ("bucket", self.bucket.as_str()),
            ("region", self.region.as_str()),
            ("access_key_id", self.access_key_id.as_str()),
            ("secret_access_key", self.secret_access_key.as_str()),
        ];

        for (field, val) in fields {
            if val.trim().is_empty() {
                return Err(ConfigError::InvalidField {
                    field,
                    reason: "must not be empty",
                });
            }
        }
        Ok(())
    }
}

impl fmt::Debug for S3Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3Config")
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"[REDACTED]")
            .field("endpoint", &self.endpoint)
            .finish()
    }
}
