use std::path::PathBuf;

use serde::Serialize;

use crate::config::{RedactedStorageDetails, ResolvedStorage, StorageKind, StorageName};

/// Secret-free view of a configured storage backend, safe for rendering in
/// web templates, API responses, and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RedactedStorageSummary {
    pub name: StorageName,
    pub kind: StorageKind,
    pub source_path: PathBuf,
    pub details: RedactedStorageDetails,
}

impl RedactedStorageSummary {
    /// Builds a redacted summary from a validated storage name and its resolved
    /// configuration.
    #[must_use]
    pub fn from_resolved(name: &StorageName, resolved: &ResolvedStorage) -> Self {
        Self {
            name: name.clone(),
            kind: resolved.config.kind(),
            source_path: resolved.source_path.clone(),
            details: RedactedStorageDetails::from_config(&resolved.config),
        }
    }

    /// Returns the base filename of [`Self::source_path`], if available.
    #[must_use]
    pub fn source_file_name(&self) -> Option<&str> {
        self.source_path.file_name().and_then(|name| name.to_str())
    }
}
