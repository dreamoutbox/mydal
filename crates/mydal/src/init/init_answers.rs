use std::path::{Path, PathBuf};

use anyhow::Result;
use mydal_core::config::discovery;
use mydal_core::config::gitignore;
use mydal_core::config::writer;
use mydal_core::config::{StorageConfig, StorageName};

use crate::init::SaveLocation;

/// Collected answers from the `mydal init` wizard, separated from interactive
/// prompts so persistence and side effects can be unit-tested cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitAnswers {
    pub name: StorageName,
    pub config: StorageConfig,
    pub location: SaveLocation,
    pub target_path: PathBuf,
    pub update_gitignore: bool,
    pub project_dir: PathBuf,
}

/// Returns `true` if `file_name` matches the `mydal.<label>.toml` pattern
/// (i.e. a secret-labelled config file rather than `mydal.toml`).
#[must_use]
pub fn is_secret_config_file(file_name: &str) -> bool {
    file_name != discovery::DEFAULT_CONFIG_FILE && discovery::is_config_file_name(file_name)
}

/// Persists `answers` into the target TOML file and optionally appends
/// `mydal.*.toml` to `<project_dir>/.gitignore`.
///
/// Returns `true` if `.gitignore` was modified.
///
/// # Errors
///
/// Returns an error if writing the TOML file or updating `.gitignore` fails.
pub fn apply_init_answers(answers: &InitAnswers) -> Result<bool> {
    writer::write_storage_entry(&answers.target_path, &answers.name, &answers.config)?;

    if answers.update_gitignore && answers.location == SaveLocation::Project {
        let gitignore_path = answers.project_dir.join(".gitignore");
        let added = gitignore::ensure_secret_pattern_in_gitignore(&gitignore_path)?;
        return Ok(added);
    }

    Ok(false)
}

/// Validates a user-entered config file name (`mydal.toml` or
/// `mydal.<label>.toml`, excluding `mydal.example.toml`).
///
/// # Errors
///
/// Returns a descriptive error string if the name is invalid.
pub fn validate_config_file_name(file_name: &str) -> Result<(), String> {
    let trimmed = file_name.trim();
    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err("enter a file name only, without directory separators".to_owned());
    }
    if discovery::is_config_file_name(trimmed) {
        return Ok(());
    }
    Err(format!(
        "file name must be '{}' or 'mydal.<label>.toml' (and not '{}')",
        discovery::DEFAULT_CONFIG_FILE,
        discovery::EXAMPLE_CONFIG_FILE
    ))
}

/// Builds suggested config file choices for `dir`, always including
/// `mydal.toml` plus any existing `mydal*.toml` files in `dir`.
#[must_use]
pub fn suggested_file_names(dir: &Path) -> Vec<String> {
    let mut names = vec![discovery::DEFAULT_CONFIG_FILE.to_owned()];

    if dir.is_dir()
        && let Ok(existing) = discovery::discover_config_files(dir)
    {
        for path in existing {
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && !names.iter().any(|existing_name| existing_name == name)
            {
                names.push(name.to_owned());
            }
        }
    }

    names
}
