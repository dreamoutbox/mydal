use std::path::PathBuf;

use anyhow::Result;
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

/// Persists `answers` into the target TOML file and optionally appends
/// `mydal.*.toml` to `<project_dir>/.gitignore`.
///
/// Returns `true` if `.gitignore` was modified.
///
/// # Errors
///
/// Returns an error if writing the TOML file or updating `.gitignore` fails.
pub fn apply_init_answers(answers: &InitAnswers) -> Result<bool> {
    answers.config.validate()?;
    writer::write_storage_entry(&answers.target_path, &answers.name, &answers.config)?;

    if answers.update_gitignore && answers.location == SaveLocation::Project {
        let gitignore_path = answers.project_dir.join(".gitignore");
        let added = gitignore::ensure_secret_pattern_in_gitignore(&gitignore_path)?;
        return Ok(added);
    }

    Ok(false)
}
