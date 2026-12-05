use std::fs;
use std::path::Path;

use crate::config::ConfigError;

/// Pattern added to `.gitignore` to keep local secret configs out of Git.
pub const SECRET_CONFIG_GITIGNORE_PATTERN: &str = "mydal.*.toml";

/// Returns `true` if `gitignore_path` already contains the `mydal.*.toml`
/// ignore pattern.
///
/// # Errors
///
/// Returns [`ConfigError::ReadFile`] if the file exists but cannot be read.
pub fn gitignore_has_secret_pattern(gitignore_path: &Path) -> Result<bool, ConfigError> {
    if !gitignore_path.exists() {
        return Ok(false);
    }

    let content = fs::read_to_string(gitignore_path).map_err(|source| ConfigError::ReadFile {
        path: gitignore_path.to_path_buf(),
        source,
    })?;
    Ok(content
        .lines()
        .any(|line| line.trim() == SECRET_CONFIG_GITIGNORE_PATTERN))
}

/// Ensures `mydal.*.toml` is listed in `gitignore_path`, creating the file if
/// missing. Returns `true` if the pattern was added, or `false` if it was
/// already present.
///
/// # Errors
///
/// Returns [`ConfigError::ReadFile`] or [`ConfigError::WriteFile`] on I/O
/// failure.
pub fn ensure_secret_pattern_in_gitignore(gitignore_path: &Path) -> Result<bool, ConfigError> {
    if gitignore_has_secret_pattern(gitignore_path)? {
        return Ok(false);
    }

    let mut content = if gitignore_path.exists() {
        fs::read_to_string(gitignore_path).map_err(|source| ConfigError::ReadFile {
            path: gitignore_path.to_path_buf(),
            source,
        })?
    } else {
        String::new()
    };

    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(SECRET_CONFIG_GITIGNORE_PATTERN);
    content.push('\n');

    fs::write(gitignore_path, content).map_err(|source| ConfigError::WriteFile {
        path: gitignore_path.to_path_buf(),
        source,
    })?;
    Ok(true)
}
