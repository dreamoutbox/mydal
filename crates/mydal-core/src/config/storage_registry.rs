use std::collections::BTreeMap;
use std::path::Path;

use crate::config::discovery;
use crate::config::{ConfigError, ConfigFile, ResolvedStorage, StorageName};

/// Merged set of storages discovered from global and project directories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StorageRegistry {
    entries: BTreeMap<StorageName, ResolvedStorage>,
}

impl StorageRegistry {
    /// Loads storages from the default global config directory (if present) and
    /// `project_dir`. Project entries override global entries of the same name.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] if any config file fails to read/parse or if the
    /// same storage name is defined twice within a single directory.
    pub fn load(project_dir: &Path) -> Result<Self, ConfigError> {
        let global_dir = discovery::default_global_config_dir();
        Self::load_from_dirs(global_dir.as_deref(), project_dir)
    }

    /// Loads storages strictly from `dir`, without merging the user's global
    /// config directory.
    ///
    /// Useful for isolated environments such as mounted container directories.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] if any config file fails to read/parse or if the
    /// same storage name is defined twice within `dir`.
    pub fn load_from_dir(dir: &Path) -> Result<Self, ConfigError> {
        Self::load_from_dirs(None, dir)
    }

    /// Loads storages from an explicit optional `global_dir` (skipped if
    /// missing) and `project_dir`.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] if any config file fails to read/parse or if the
    /// same storage name is defined twice within a single directory.
    pub fn load_from_dirs(
        global_dir: Option<&Path>,
        project_dir: &Path,
    ) -> Result<Self, ConfigError> {
        let mut merged = BTreeMap::new();

        if let Some(dir) = global_dir
            && dir.is_dir()
        {
            merged = load_directory(dir)?;
        }

        if project_dir.is_dir() {
            let project_entries = load_directory(project_dir)?;
            for (name, resolved) in project_entries {
                if let Some(previous) = merged.get(&name) {
                    tracing::debug!(
                        storage = %name,
                        global_path = %previous.source_path.display(),
                        project_path = %resolved.source_path.display(),
                        "project storage overrides global storage"
                    );
                }
                merged.insert(name, resolved);
            }
        }

        Ok(Self { entries: merged })
    }

    /// Looks up a storage entry by its raw name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ResolvedStorage> {
        let key = StorageName::new(name).ok()?;
        self.entries.get(&key)
    }

    /// Returns all resolved storages keyed by validated name.
    #[must_use]
    pub fn entries(&self) -> &BTreeMap<StorageName, ResolvedStorage> {
        &self.entries
    }

    /// Returns the number of configured storages.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no storages are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn load_directory(dir: &Path) -> Result<BTreeMap<StorageName, ResolvedStorage>, ConfigError> {
    let files = discovery::discover_config_files(dir)?;
    let mut entries: BTreeMap<StorageName, ResolvedStorage> = BTreeMap::new();

    for path in files {
        let parsed = ConfigFile::load(&path)?;
        for (name, config) in parsed.storage {
            if let Some(existing) = entries.get(&name) {
                return Err(ConfigError::DuplicateStorage {
                    name: name.to_string(),
                    first_path: existing.source_path.clone(),
                    second_path: path,
                });
            }
            entries.insert(
                name,
                ResolvedStorage {
                    config,
                    // Each entry owns the source file path for write-back in `init`/`auth`.
                    source_path: path.clone(),
                },
            );
        }
    }

    Ok(entries)
}
