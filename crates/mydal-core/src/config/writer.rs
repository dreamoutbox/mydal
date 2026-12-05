use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Table, value};

use crate::config::{ConfigError, StorageConfig, StorageName};

/// Inserts or replaces `[storage.<name>]` in an existing TOML document string
/// while preserving comments, formatting, and unrelated entries.
///
/// # Errors
///
/// Returns [`ConfigError::EditToml`] if `existing` is not valid TOML.
pub fn upsert_storage_in_toml(
    existing: Option<&str>,
    path: &Path,
    name: &StorageName,
    config: &StorageConfig,
) -> Result<String, ConfigError> {
    let mut doc = match existing {
        Some(raw) => raw
            .parse::<DocumentMut>()
            .map_err(|source| ConfigError::EditToml {
                path: path.to_path_buf(),
                source,
            })?,
        None => DocumentMut::new(),
    };

    if !doc.contains_key("storage") {
        let mut storage_table = Table::new();
        storage_table.set_implicit(true);
        doc["storage"] = Item::Table(storage_table);
    }

    let storage_table = doc["storage"]
        .as_table_mut()
        .ok_or_else(|| ConfigError::WriteFile {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "existing 'storage' key is not a TOML table",
            ),
        })?;
    storage_table.set_implicit(true);

    let mut new_table = build_storage_table(config);
    if let Some(existing_table) = storage_table.get(name.as_str()).and_then(Item::as_table) {
        // Preserve leading comments/whitespace attached to the overwritten table header.
        *new_table.decor_mut() = existing_table.decor().clone();
    }
    storage_table[name.as_str()] = Item::Table(new_table);

    let mut rendered = doc.to_string();
    if !rendered.ends_with('\n') {
        rendered.push('\n');
    }
    Ok(rendered)
}

/// Checks whether `[storage.<name>]` is already present in `path`.
///
/// Returns `Ok(false)` if `path` does not exist yet.
///
/// # Errors
///
/// Returns [`ConfigError::ReadFile`] or [`ConfigError::EditToml`] if the file
/// exists but cannot be read or parsed.
pub fn storage_exists_in_file(path: &Path, name: &StorageName) -> Result<bool, ConfigError> {
    if !path.exists() {
        return Ok(false);
    }

    let raw = fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    let doc = raw
        .parse::<DocumentMut>()
        .map_err(|source| ConfigError::EditToml {
            path: path.to_path_buf(),
            source,
        })?;

    let exists = doc
        .get("storage")
        .and_then(Item::as_table)
        .is_some_and(|table| table.contains_key(name.as_str()));
    Ok(exists)
}

/// Writes or updates `[storage.<name>]` in `path`, creating parent directories
/// if needed and applying `0600` permissions on Unix.
///
/// # Errors
///
/// Returns [`ConfigError`] on I/O or TOML editing errors.
pub fn write_storage_entry(
    path: &Path,
    name: &StorageName,
    config: &StorageConfig,
) -> Result<(), ConfigError> {
    let existing = if path.exists() {
        Some(
            fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
                path: path.to_path_buf(),
                source,
            })?,
        )
    } else {
        None
    };

    let rendered = upsert_storage_in_toml(existing.as_deref(), path, name, config)?;
    write_secret_file(path, &rendered)
}

/// Removes `[storage.<name>]` from `existing` TOML text while preserving
/// comments, formatting, and sibling storages.
///
/// Returns `(rendered, true)` if the storage was found and removed, or
/// `(existing.to_owned(), false)` if `[storage.<name>]` was absent.
///
/// # Errors
///
/// Returns [`ConfigError::EditToml`] if `existing` is invalid TOML.
pub fn remove_storage_from_toml(
    existing: &str,
    path: &Path,
    name: &StorageName,
) -> Result<(String, bool), ConfigError> {
    let mut doc = existing
        .parse::<DocumentMut>()
        .map_err(|source| ConfigError::EditToml {
            path: path.to_path_buf(),
            source,
        })?;

    let removed = doc
        .get_mut("storage")
        .and_then(Item::as_table_mut)
        .and_then(|storages| storages.remove(name.as_str()))
        .is_some();

    if !removed {
        return Ok((existing.to_owned(), false));
    }

    if let Some(storage_table) = doc.get("storage").and_then(Item::as_table)
        && storage_table.is_empty()
    {
        doc.remove("storage");
    }

    let mut rendered = doc.to_string();
    if !rendered.is_empty() && !rendered.ends_with('\n') {
        rendered.push('\n');
    }
    Ok((rendered, true))
}

/// Deletes `[storage.<name>]` from `path` if present, writing the updated file
/// back with `0600` permissions on Unix.
///
/// Returns `Ok(false)` when `path` does not exist or `[storage.<name>]` is not
/// present in `path`.
///
/// # Errors
///
/// Returns [`ConfigError`] on I/O or TOML editing failure.
pub fn delete_storage_entry(path: &Path, name: &StorageName) -> Result<bool, ConfigError> {
    if !path.exists() {
        return Ok(false);
    }

    let existing = fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    let (rendered, removed) = remove_storage_from_toml(&existing, path, name)?;
    if !removed {
        return Ok(false);
    }

    write_secret_file(path, &rendered)?;
    Ok(true)
}

/// Updates only the `refresh_token` key inside `[storage.<name>]` in `existing`
/// TOML text, preserving comments and all other storages and keys.
///
/// # Errors
///
/// Returns [`ConfigError::EditToml`] if `existing` is invalid TOML, or
/// [`ConfigError::WriteFile`] if `[storage.<name>]` is missing.
pub fn update_dropbox_refresh_token_in_toml(
    existing: &str,
    path: &Path,
    name: &StorageName,
    refresh_token: &str,
) -> Result<String, ConfigError> {
    let mut doc = existing
        .parse::<DocumentMut>()
        .map_err(|source| ConfigError::EditToml {
            path: path.to_path_buf(),
            source,
        })?;

    let entry = doc
        .get_mut("storage")
        .and_then(Item::as_table_mut)
        .and_then(|storages| storages.get_mut(name.as_str()))
        .and_then(Item::as_table_mut)
        .ok_or_else(|| ConfigError::WriteFile {
            path: path.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("storage table '[storage.{name}]' not found"),
            ),
        })?;

    entry["refresh_token"] = value(refresh_token);

    let mut rendered = doc.to_string();
    if !rendered.ends_with('\n') {
        rendered.push('\n');
    }
    Ok(rendered)
}

/// Reads `path`, updates `refresh_token` for `[storage.<name>]`, and writes
/// the file back with `0600` permissions on Unix.
///
/// # Errors
///
/// Returns [`ConfigError`] on I/O or TOML editing failure.
pub fn update_dropbox_refresh_token(
    path: &Path,
    name: &StorageName,
    refresh_token: &str,
) -> Result<(), ConfigError> {
    let existing = fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    let rendered = update_dropbox_refresh_token_in_toml(&existing, path, name, refresh_token)?;
    write_secret_file(path, &rendered)
}

/// Writes `content` to `path` with restricted (`0600` on Unix) permissions,
/// creating parent directories as needed.
///
/// # Errors
///
/// Returns [`ConfigError::WriteFile`] on any filesystem error.
pub fn write_secret_file(path: &Path, content: &str) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| ConfigError::WriteFile {
            path: path.to_path_buf(),
            source,
        })?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|source| ConfigError::WriteFile {
                path: path.to_path_buf(),
                source,
            })?;
        file.write_all(content.as_bytes())
            .map_err(|source| ConfigError::WriteFile {
                path: path.to_path_buf(),
                source,
            })?;
        // Ensure pre-existing files also tighten to 0600.
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(path, perms).map_err(|source| ConfigError::WriteFile {
            path: path.to_path_buf(),
            source,
        })?;
    }

    #[cfg(not(unix))]
    {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .map_err(|source| ConfigError::WriteFile {
                path: path.to_path_buf(),
                source,
            })?;
        file.write_all(content.as_bytes())
            .map_err(|source| ConfigError::WriteFile {
                path: path.to_path_buf(),
                source,
            })?;
    }

    Ok(())
}

fn build_storage_table(config: &StorageConfig) -> Table {
    let mut table = Table::new();
    match config {
        StorageConfig::S3(s3) => {
            table["type"] = value("s3");
            table["bucket"] = value(s3.bucket.as_str());
            table["region"] = value(s3.region.as_str());
            if let Some(endpoint) = s3.endpoint.as_deref()
                && !endpoint.trim().is_empty()
            {
                table["endpoint"] = value(endpoint);
            }
            table["access_key_id"] = value(s3.access_key_id.as_str());
            table["secret_access_key"] = value(s3.secret_access_key.as_str());
        }
        StorageConfig::Dropbox(dropbox) => {
            table["type"] = value("dropbox");
            table["app_key"] = value(dropbox.app_key.as_str());
            table["app_secret"] = value(dropbox.app_secret.as_str());
            table["refresh_token"] = value(dropbox.refresh_token.as_str());
        }
    }
    table
}
