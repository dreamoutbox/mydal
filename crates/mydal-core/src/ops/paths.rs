use std::path::{Path, PathBuf};

use crate::ops::OpsError;

/// Normalizes a user-supplied remote directory path for OpenDAL `lister_with`.
///
/// Root (`""` or `"/"`) maps to `""`; non-empty paths have leading slashes
/// removed and a trailing `/` ensured.
#[must_use]
pub fn normalize_list_prefix(remote: &str) -> String {
    let trimmed = remote.trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}/")
    }
}

/// Normalizes a remote object path (strips leading `/` and rejects directory
/// or empty paths).
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is empty or ends with `/`.
pub fn normalize_remote_object_path(remote: &str) -> Result<String, OpsError> {
    if remote.ends_with('/') {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "expected a file path, not a directory ending with '/'",
        });
    }

    let trimmed = remote.trim_start_matches('/');
    if trimmed.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "remote path must not be empty",
        });
    }

    Ok(trimmed.to_owned())
}

/// Resolves the remote upload destination path.
///
/// If `remote` ends with `/` (or is `"/"`), the file name of `local` is
/// appended. Leading slashes are stripped to match OpenDAL path conventions.
///
/// # Errors
///
/// Returns [`OpsError::InvalidLocalPath`] if `local` has no file name when
/// `remote` ends with `/`, or [`OpsError::InvalidRemotePath`] if `remote` is
/// empty.
pub fn resolve_upload_remote_path(local: &Path, remote: &str) -> Result<String, OpsError> {
    if remote.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "remote path must not be empty",
        });
    }

    if remote.ends_with('/') {
        let file_name = local
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| OpsError::InvalidLocalPath {
                path: local.to_path_buf(),
                reason: "could not determine UTF-8 file name to append to remote directory",
            })?;

        let prefix = remote.trim_matches('/');
        return if prefix.is_empty() {
            Ok(file_name.to_owned())
        } else {
            Ok(format!("{prefix}/{file_name}"))
        };
    }

    normalize_remote_object_path(remote)
}

/// Resolves the local download destination path.
///
/// If `local` is an existing directory (or ends with a path separator), the
/// base file name of `remote` is appended to `local`.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is not a valid object
/// path with a file name component.
pub fn resolve_download_local_path(remote: &str, local: &Path) -> Result<PathBuf, OpsError> {
    let normalized_remote = normalize_remote_object_path(remote)?;
    let remote_file_name = normalized_remote
        .rsplit('/')
        .next()
        .filter(|segment| !segment.is_empty())
        .ok_or_else(|| OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "remote path has no file name",
        })?;

    let trailing_sep = local
        .to_str()
        .is_some_and(|s| s.ends_with('/') || s.ends_with(std::path::MAIN_SEPARATOR));

    if local.is_dir() || trailing_sep {
        Ok(local.join(remote_file_name))
    } else {
        Ok(local.to_path_buf())
    }
}
