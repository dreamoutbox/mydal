use std::path::PathBuf;

use crate::config::StorageConfig;

/// A validated storage configuration paired with the file it was loaded from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStorage {
    pub config: StorageConfig,
    pub source_path: PathBuf,
}
