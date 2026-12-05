use std::path::{Component, Path, PathBuf};

use crate::ops::{DeleteTarget, OpsError};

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

/// Normalizes a remote delete target, rejecting empty or root (`"/"`) paths.
///
/// Paths ending with `/` resolve to [`DeleteTarget::Directory`]; other paths
/// resolve to [`DeleteTarget::Path`] and may match either a file or a
/// directory prefix.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is empty or refers to
/// the storage root (`"/"`).
pub fn normalize_delete_target(remote: &str) -> Result<DeleteTarget, OpsError> {
    let trimmed = remote.trim_matches('/');
    if trimmed.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "refusing to delete empty or root remote path",
        });
    }

    if remote.ends_with('/') {
        Ok(DeleteTarget::Directory(format!("{trimmed}/")))
    } else {
        Ok(DeleteTarget::Path(trimmed.to_owned()))
    }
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

/// Joins a remote base directory (`"/"`, `"/mydir"`, or `"/mydir/"`) with a
/// relative local file path using `/` separators for object storage keys.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote_dir` is empty or
/// [`OpsError::InvalidLocalPath`] if `relative_local` contains non-UTF-8
/// components or has no normal segments.
pub fn join_remote_dir_path(remote_dir: &str, relative_local: &Path) -> Result<String, OpsError> {
    if remote_dir.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote_dir.to_owned(),
            reason: "remote path must not be empty",
        });
    }

    let mut segments = Vec::new();
    for component in relative_local.components() {
        if let Component::Normal(segment) = component {
            let text = segment.to_str().ok_or_else(|| OpsError::InvalidLocalPath {
                path: relative_local.to_path_buf(),
                reason: "path contains non-UTF-8 characters",
            })?;
            segments.push(text);
        }
    }

    if segments.is_empty() {
        return Err(OpsError::InvalidLocalPath {
            path: relative_local.to_path_buf(),
            reason: "relative path has no file name",
        });
    }

    let rel_joined = segments.join("/");
    let prefix = remote_dir.trim_matches('/');
    if prefix.is_empty() {
        Ok(rel_joined)
    } else {
        Ok(format!("{prefix}/{rel_joined}"))
    }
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

/// Maps a remote object path under `prefix` (normalized via
/// [`normalize_list_prefix`]) to its destination path inside `local_dir`,
/// rejecting any path-traversal segments (`..` or root prefixes).
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `entry_path` does not sit under
/// `prefix`, is empty, or contains unsafe path components.
pub fn resolve_download_dir_entry_path(
    prefix: &str,
    entry_path: &str,
    local_dir: &Path,
) -> Result<PathBuf, OpsError> {
    let trimmed_entry = entry_path.trim_start_matches('/');
    let relative = if prefix.is_empty() {
        trimmed_entry
    } else {
        trimmed_entry
            .strip_prefix(prefix)
            .ok_or_else(|| OpsError::InvalidRemotePath {
                path: entry_path.to_owned(),
                reason: "remote entry does not match requested directory prefix",
            })?
    };

    let relative = relative.trim_start_matches('/');
    if relative.is_empty() || relative.ends_with('/') {
        return Err(OpsError::InvalidRemotePath {
            path: entry_path.to_owned(),
            reason: "expected a remote file path inside directory",
        });
    }

    let mut dest = local_dir.to_path_buf();
    let mut segment_count = 0usize;
    for segment in relative.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." || segment.contains('\\') {
            return Err(OpsError::InvalidRemotePath {
                path: entry_path.to_owned(),
                reason: "remote path contains unsafe traversal segment",
            });
        }
        dest.push(segment);
        segment_count += 1;
    }

    if segment_count == 0 {
        return Err(OpsError::InvalidRemotePath {
            path: entry_path.to_owned(),
            reason: "remote entry has no relative file path",
        });
    }

    Ok(dest)
}

/// Joins a normalized directory prefix (`""` or `"dir/"`) with a bare child
/// name returned by backends whose lister emits basenames (such as Dropbox).
#[must_use]
pub fn join_listed_child(parent_prefix: &str, child_name: &str) -> String {
    let trimmed_child = child_name.trim_start_matches('/');
    if parent_prefix.is_empty() {
        trimmed_child.to_owned()
    } else {
        format!("{parent_prefix}{trimmed_child}")
    }
}

/// Normalizes a remote directory path for creation, ensuring a trailing `/` and
/// rejecting empty, root (`"/"`), or traversal (`".."`) paths.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is empty, refers to root,
/// or contains `".."` or backslashes.
pub fn normalize_directory_path(remote: &str) -> Result<String, OpsError> {
    let trimmed = remote.trim_matches('/');
    if trimmed.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "directory path must not be empty or root",
        });
    }

    let mut segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." || segment.contains('\\') {
            return Err(OpsError::InvalidRemotePath {
                path: remote.to_owned(),
                reason: "directory path contains unsafe traversal segment",
            });
        }
        segments.push(segment);
    }

    if segments.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "directory path has no valid segments",
        });
    }

    Ok(format!("{}/", segments.join("/")))
}
