use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::APP_NAME;
use crate::config::ConfigError;

/// Example configuration file name that is always skipped during discovery.
pub const EXAMPLE_CONFIG_FILE: &str = "mydal.example.toml";

/// Default configuration file name.
pub const DEFAULT_CONFIG_FILE: &str = "mydal.toml";

/// Returns the default global config directory (`$XDG_CONFIG_HOME/mydal` or
/// `~/.config/mydal` on Unix; platform config dir on other targets).
#[must_use]
pub fn default_global_config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join(APP_NAME));
    }

    #[cfg(unix)]
    {
        dirs::home_dir().map(|home| home.join(".config").join(APP_NAME))
    }

    #[cfg(not(unix))]
    {
        dirs::config_dir().map(|dir| dir.join(APP_NAME))
    }
}

/// Checks whether `file_name` matches `mydal.toml` or `mydal.<label>.toml`,
/// excluding `mydal.example.toml`.
#[must_use]
pub fn is_config_file_name(file_name: &str) -> bool {
    if file_name == DEFAULT_CONFIG_FILE {
        return true;
    }

    if file_name == EXAMPLE_CONFIG_FILE {
        return false;
    }

    let Some(rest) = file_name.strip_prefix("mydal.") else {
        return false;
    };
    let Some(label) = rest.strip_suffix(".toml") else {
        return false;
    };

    !label.is_empty() && !label.starts_with('.') && !label.ends_with('.')
}

/// Returns all matching config files in `dir` in deterministic sorted order.
///
/// # Errors
///
/// Returns [`ConfigError::ReadDir`] if `dir` cannot be listed.
pub fn discover_config_files(dir: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    let entries = fs::read_dir(dir).map_err(|source| ConfigError::ReadDir {
        path: dir.to_path_buf(),
        source,
    })?;

    let mut files = Vec::new();
    for entry_result in entries {
        let entry = entry_result.map_err(|source| ConfigError::ReadDir {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_config_file_name(name) {
            files.push(path);
        }
    }

    files.sort();
    Ok(files)
}
