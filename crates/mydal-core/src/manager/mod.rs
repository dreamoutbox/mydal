//! Reusable multi-storage manager for long-lived applications (`mydal-web` and
//! future extension crates).

mod error;
mod storage_manager;
mod storage_manager_options;
mod storage_update;

#[cfg(test)]
mod storage_manager_test;

pub use error::ManagerError;
pub use storage_manager::StorageManager;
pub use storage_manager_options::StorageManagerOptions;
pub use storage_update::StorageUpdate;
