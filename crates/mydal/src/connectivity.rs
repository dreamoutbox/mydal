use anyhow::{Context, Result};
use mydal_core::config::{StorageConfig, StorageName};
use mydal_core::ops;

/// Builds an OpenDAL operator for `name` and verifies connectivity, printing a
/// confirmation line on success.
///
/// # Errors
///
/// Returns an error if operator initialization or the connectivity check fails.
pub async fn check_storage_connectivity(name: &StorageName, config: &StorageConfig) -> Result<()> {
    ops::verify_storage_connectivity(name, config)
        .await
        .with_context(|| format!("connectivity check failed for storage '{name}'"))?;
    println!("Connectivity check succeeded for '{name}'.");
    Ok(())
}
