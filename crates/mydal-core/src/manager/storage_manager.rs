use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

use opendal::Operator;

use crate::config::discovery;
use crate::config::writer;
use crate::config::{
    ConfigError, RedactedStorageSummary, ResolvedStorage, StorageConfig, StorageName,
    StorageRegistry,
};
use crate::manager::{ManagerError, StorageManagerOptions, StorageUpdate};
use crate::operator::build_operator;
use crate::ops;

/// Thread-safe facade for managing multiple configured storage backends over
/// the lifetime of a long-running application (such as `mydal-web` or future
/// extension crates).
#[derive(Debug)]
pub struct StorageManager {
    options: StorageManagerOptions,
    registry: RwLock<StorageRegistry>,
}

impl StorageManager {
    /// Creates a [`StorageManager`] from `options` and loads the initial
    /// storage registry from disk.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::Config`] if loading or parsing config files
    /// fails.
    pub fn load(options: StorageManagerOptions) -> Result<Self, ManagerError> {
        let registry = load_registry(&options)?;
        Ok(Self {
            options,
            registry: RwLock::new(registry),
        })
    }

    /// Creates an isolated [`StorageManager`] rooted strictly at `config_dir`
    /// without merging host global configuration.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::Config`] if loading or parsing config files
    /// fails.
    pub fn from_dir(config_dir: impl Into<PathBuf>) -> Result<Self, ManagerError> {
        Self::load(StorageManagerOptions {
            config_dir: config_dir.into(),
            ..StorageManagerOptions::default()
        })
    }

    /// Returns the primary managed configuration directory.
    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.options.config_dir
    }

    /// Probes whether [`Self::config_dir`] currently accepts writes (detecting
    /// both Unix permissions and read-only container bind mounts).
    #[must_use]
    pub fn is_config_dir_writable(&self) -> bool {
        let dir = &self.options.config_dir;
        if !dir.is_dir() {
            return dir
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .is_some_and(probe_dir_writable);
        }
        probe_dir_writable(dir)
    }

    /// Re-scans the configured directory (and global directory if enabled) and
    /// atomically swaps the in-memory registry snapshot, returning the count of
    /// discovered storages.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::Config`] if re-reading fails or
    /// [`ManagerError::LockPoisoned`] if the internal lock is poisoned.
    pub fn reload(&self) -> Result<usize, ManagerError> {
        let fresh = load_registry(&self.options)?;
        let count = fresh.len();
        let mut guard = self
            .registry
            .write()
            .map_err(|_| ManagerError::LockPoisoned)?;
        *guard = fresh;
        tracing::debug!(count, dir = %self.options.config_dir.display(), "reloaded storage registry");
        Ok(count)
    }

    /// Returns secret-free summaries for all configured storages in
    /// deterministic sorted order.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::LockPoisoned`] if the internal lock is poisoned.
    pub fn list_storages(&self) -> Result<Vec<RedactedStorageSummary>, ManagerError> {
        let guard = self
            .registry
            .read()
            .map_err(|_| ManagerError::LockPoisoned)?;
        let summaries = guard
            .entries()
            .iter()
            .map(|(name, resolved)| RedactedStorageSummary::from_resolved(name, resolved))
            .collect();
        Ok(summaries)
    }

    /// Looks up a resolved storage entry (including credentials) by validated
    /// name.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::UnknownStorage`] if absent or
    /// [`ManagerError::LockPoisoned`] if the lock is poisoned.
    pub fn get_storage(&self, name: &StorageName) -> Result<ResolvedStorage, ManagerError> {
        let guard = self
            .registry
            .read()
            .map_err(|_| ManagerError::LockPoisoned)?;
        guard
            .entries()
            .get(name)
            // Clone so callers do not hold the RwLock read guard across async I/O.
            .cloned()
            .ok_or_else(|| ManagerError::UnknownStorage {
                name: name.to_string(),
            })
    }

    /// Looks up a redacted summary for `name`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::UnknownStorage`] if absent or
    /// [`ManagerError::LockPoisoned`] if the lock is poisoned.
    pub fn get_storage_summary(
        &self,
        name: &StorageName,
    ) -> Result<RedactedStorageSummary, ManagerError> {
        let resolved = self.get_storage(name)?;
        Ok(RedactedStorageSummary::from_resolved(name, &resolved))
    }

    /// Returns suggested config file names for [`Self::config_dir`] (`mydal.toml`
    /// plus any existing `mydal.<label>.toml` files).
    #[must_use]
    pub fn config_files(&self) -> Vec<String> {
        discovery::suggested_file_names(&self.options.config_dir)
    }

    /// Builds a fresh OpenDAL [`Operator`] for `name`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::UnknownStorage`] or [`ManagerError::Operator`].
    pub fn operator(&self, name: &StorageName) -> Result<Operator, ManagerError> {
        let resolved = self.get_storage(name)?;
        Ok(build_operator(name, &resolved.config)?)
    }

    /// Verifies remote connectivity for `name`.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError::UnknownStorage`] or [`ManagerError::Ops`].
    pub async fn check_connectivity(&self, name: &StorageName) -> Result<(), ManagerError> {
        let resolved = self.get_storage(name)?;
        ops::verify_storage_connectivity(name, &resolved.config).await?;
        Ok(())
    }

    /// Inserts or replaces `[storage.<name>]` in `file_name` inside
    /// [`Self::config_dir`], rejecting duplicate names across different files
    /// in the same directory, then reloads the registry.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] if `file_name` or `config` is invalid, `name`
    /// already exists in another config file inside `config_dir`, the config
    /// directory is read-only, or writing/reloading fails.
    pub fn upsert_storage(
        &self,
        file_name: &str,
        name: &StorageName,
        config: &StorageConfig,
    ) -> Result<PathBuf, ManagerError> {
        discovery::validate_config_file_name(file_name)?;
        config.validate()?;

        let trimmed_file = file_name.trim();
        let target_path = self.options.config_dir.join(trimmed_file);

        // Prevent creating a duplicate storage across sibling files in config_dir.
        let local_registry = StorageRegistry::load_from_dir(&self.options.config_dir)?;
        if let Some(existing) = local_registry.entries().get(name)
            && existing.source_path != target_path
        {
            return Err(ManagerError::DuplicateStorage {
                name: name.to_string(),
                existing_path: existing.source_path.clone(),
            });
        }

        writer::write_storage_entry(&target_path, name, config)
            .map_err(|err| self.map_write_error(err))?;
        self.reload()?;
        Ok(target_path)
    }

    /// Updates an existing managed storage in its source file, preserving
    /// omitted secret fields when the backend kind is unchanged, then reloads
    /// the registry.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] if `name` is unknown, comes from outside
    /// `config_dir`, validation fails, or the directory is read-only.
    pub fn update_storage(
        &self,
        name: &StorageName,
        update: &StorageUpdate,
    ) -> Result<PathBuf, ManagerError> {
        let existing = self.get_storage(name)?;
        self.ensure_path_in_managed_dir(name, &existing.source_path)?;

        let merged = update.apply_to(&existing.config)?;
        writer::write_storage_entry(&existing.source_path, name, &merged)
            .map_err(|err| self.map_write_error(err))?;
        self.reload()?;
        Ok(existing.source_path)
    }

    /// Deletes `[storage.<name>]` from its source TOML file inside
    /// [`Self::config_dir`] and reloads the registry.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] if `name` is unknown, outside `config_dir`, or
    /// the directory is read-only.
    pub fn delete_storage(&self, name: &StorageName) -> Result<PathBuf, ManagerError> {
        let existing = self.get_storage(name)?;
        self.ensure_path_in_managed_dir(name, &existing.source_path)?;

        writer::delete_storage_entry(&existing.source_path, name)
            .map_err(|err| self.map_write_error(err))?;
        self.reload()?;
        Ok(existing.source_path)
    }

    /// Updates `refresh_token` for an existing Dropbox storage in its source
    /// file and reloads the registry.
    ///
    /// # Errors
    ///
    /// Returns [`ManagerError`] if `name` is unknown, not a Dropbox storage,
    /// outside `config_dir`, `refresh_token` is blank, or the directory is
    /// read-only.
    pub fn update_dropbox_refresh_token(
        &self,
        name: &StorageName,
        refresh_token: &str,
    ) -> Result<PathBuf, ManagerError> {
        let trimmed = refresh_token.trim();
        if trimmed.is_empty() {
            return Err(ConfigError::InvalidField {
                field: "refresh_token",
                reason: "must not be empty",
            }
            .into());
        }

        let existing = self.get_storage(name)?;
        if !matches!(existing.config, StorageConfig::Dropbox(_)) {
            return Err(ManagerError::NotDropbox {
                name: name.to_string(),
            });
        }
        self.ensure_path_in_managed_dir(name, &existing.source_path)?;

        writer::update_dropbox_refresh_token(&existing.source_path, name, trimmed)
            .map_err(|err| self.map_write_error(err))?;
        self.reload()?;
        Ok(existing.source_path)
    }

    fn ensure_path_in_managed_dir(
        &self,
        name: &StorageName,
        source_path: &Path,
    ) -> Result<(), ManagerError> {
        let Some(parent) = source_path.parent() else {
            return Err(ManagerError::ConfigOutsideManagedDir {
                name: name.to_string(),
                source_path: source_path.to_path_buf(),
            });
        };

        if parent != self.options.config_dir {
            return Err(ManagerError::ConfigOutsideManagedDir {
                name: name.to_string(),
                source_path: source_path.to_path_buf(),
            });
        }
        Ok(())
    }

    fn map_write_error(&self, err: ConfigError) -> ManagerError {
        if let ConfigError::WriteFile { source, .. } = &err
            && is_readonly_io_error(source)
        {
            return ManagerError::ReadOnlyConfigDir {
                path: self.options.config_dir.clone(),
            };
        }
        ManagerError::Config(err)
    }
}

fn load_registry(options: &StorageManagerOptions) -> Result<StorageRegistry, ConfigError> {
    if !options.include_global {
        return StorageRegistry::load_from_dir(&options.config_dir);
    }

    let global_dir = options
        .global_dir
        .clone()
        .or_else(discovery::default_global_config_dir);
    StorageRegistry::load_from_dirs(global_dir.as_deref(), &options.config_dir)
}

fn is_readonly_io_error(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
    ) || err
        .raw_os_error()
        .is_some_and(|code| code == 13 || code == 30)
}

fn probe_dir_writable(dir: &Path) -> bool {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let probe = dir.join(format!(".mydal-write-probe-{}-{nanos}", std::process::id()));

    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            // Best-effort cleanup of the temporary writability probe file.
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}
