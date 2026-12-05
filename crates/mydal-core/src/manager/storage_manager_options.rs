use std::path::PathBuf;

/// Options controlling how [`crate::manager::StorageManager`] discovers and
/// manages configuration files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageManagerOptions {
    /// Primary directory containing `mydal.toml` and `mydal.<label>.toml`.
    pub config_dir: PathBuf,
    /// When `true`, merges the global config directory under `config_dir`
    /// entries. Defaults to `false` for deterministic isolated/container setups.
    pub include_global: bool,
    /// Optional explicit global config directory override when `include_global`
    /// is `true`. When `None`, uses [`crate::config::discovery::default_global_config_dir`].
    pub global_dir: Option<PathBuf>,
}

impl Default for StorageManagerOptions {
    fn default() -> Self {
        Self {
            config_dir: PathBuf::from("."),
            include_global: false,
            global_dir: None,
        }
    }
}
