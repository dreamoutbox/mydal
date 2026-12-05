use mydal_core::config::{ResolvedStorage, StorageName};

use crate::cli::StorageAction;

/// Validated storage target and action ready for execution.
#[derive(Debug)]
pub struct ResolvedDispatch {
    pub name: StorageName,
    pub storage: ResolvedStorage,
    pub action: StorageAction,
}
