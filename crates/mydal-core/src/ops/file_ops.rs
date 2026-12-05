use std::path::Path;

use futures::TryStreamExt;
use opendal::{ErrorKind, Operator};
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::Instrument;

use crate::ops::paths;
use crate::ops::{OpsError, TransferSummary};

/// Streaming transfer chunk size (256 KiB).
const TRANSFER_CHUNK_SIZE: usize = 256 * 1024;

fn storage_err(
    operation: &'static str,
    path: impl Into<String>,
    source: opendal::Error,
) -> OpsError {
    OpsError::Storage {
        operation,
        path: path.into(),
        source: Box::new(source),
    }
}

/// Lists entries under `remote` (one path per item, directories ending in `/`).
///
/// # Errors
///
/// Returns [`OpsError::Storage`] if OpenDAL fails to list the remote prefix.
pub async fn list_files(
    op: &Operator,
    remote: &str,
    recursive: bool,
) -> Result<Vec<String>, OpsError> {
    let prefix = paths::normalize_list_prefix(remote);
    let span = tracing::info_span!("list_files", %prefix, recursive);

    async move {
        let mut lister = op
            .lister_with(&prefix)
            .recursive(recursive)
            .await
            .map_err(|source| storage_err("list", &prefix, source))?;

        let mut results = Vec::new();
        while let Some(entry) = lister
            .try_next()
            .await
            .map_err(|source| storage_err("list", &prefix, source))?
        {
            let entry_path = entry.path();
            if entry_path.is_empty() || entry_path == prefix {
                continue;
            }
            if entry.metadata().is_dir() && !entry_path.ends_with('/') {
                results.push(format!("{entry_path}/"));
            } else {
                results.push(entry_path.to_owned());
            }
        }

        results.sort();
        tracing::debug!(count = results.len(), "listed entries");
        Ok(results)
    }
    .instrument(span)
    .await
}

/// Streams a local file to remote storage, overwriting any existing object.
///
/// # Errors
///
/// Returns [`OpsError`] if the paths are invalid, the local file cannot be
/// read, or OpenDAL fails during streaming or commit.
pub async fn upload_file(
    op: &Operator,
    local: &Path,
    remote: &str,
) -> Result<TransferSummary, OpsError> {
    let remote_path = paths::resolve_upload_remote_path(local, remote)?;
    let span = tracing::info_span!(
        "upload_file",
        local = %local.display(),
        remote = %remote_path
    );

    async move {
        let meta = fs::metadata(local)
            .await
            .map_err(|source| OpsError::LocalIo {
                path: local.to_path_buf(),
                source,
            })?;
        if !meta.is_file() {
            return Err(OpsError::InvalidLocalPath {
                path: local.to_path_buf(),
                reason: "source path is not a regular file",
            });
        }

        let mut file = File::open(local)
            .await
            .map_err(|source| OpsError::LocalIo {
                path: local.to_path_buf(),
                source,
            })?;

        let mut writer = op
            .writer(&remote_path)
            .await
            .map_err(|source| storage_err("upload", &remote_path, source))?;

        let mut buffer = vec![0u8; TRANSFER_CHUNK_SIZE];
        let mut total_bytes: u64 = 0;

        loop {
            let read_len = match file.read(&mut buffer).await {
                Ok(n) => n,
                Err(source) => {
                    // Best-effort abort of the incomplete multipart upload.
                    let _ = writer.abort().await;
                    return Err(OpsError::LocalIo {
                        path: local.to_path_buf(),
                        source,
                    });
                }
            };
            if read_len == 0 {
                break;
            }

            if let Err(source) = writer.write_from(&buffer[..read_len]).await {
                // Best-effort abort before returning the storage write error.
                let _ = writer.abort().await;
                return Err(storage_err("upload", remote_path, source));
            }
            total_bytes += read_len as u64;
        }

        writer
            .close()
            .await
            .map_err(|source| storage_err("upload", &remote_path, source))?;

        tracing::debug!(bytes = total_bytes, "upload complete");
        Ok(TransferSummary {
            local_path: local.to_path_buf(),
            remote_path,
            bytes: total_bytes,
        })
    }
    .instrument(span)
    .await
}

/// Streams a remote object to a local file.
///
/// Refuses to overwrite an existing local file unless `force` is `true`.
///
/// # Errors
///
/// Returns [`OpsError`] if the local file already exists (without `force`),
/// the remote object does not exist, or streaming fails.
pub async fn download_file(
    op: &Operator,
    remote: &str,
    local: &Path,
    force: bool,
) -> Result<TransferSummary, OpsError> {
    let remote_path = paths::normalize_remote_object_path(remote)?;
    let local_path = paths::resolve_download_local_path(&remote_path, local)?;
    let span = tracing::info_span!(
        "download_file",
        remote = %remote_path,
        local = %local_path.display(),
        force
    );

    async move {
        if !force && local_path.exists() {
            return Err(OpsError::LocalFileExists { path: local_path });
        }

        // Verify object exists before creating/truncating the local target file.
        if let Err(source) = op.stat(&remote_path).await {
            if source.kind() == ErrorKind::NotFound {
                return Err(OpsError::RemoteNotFound { path: remote_path });
            }
            return Err(storage_err("download", remote_path, source));
        }

        let reader = op
            .reader(&remote_path)
            .await
            .map_err(|source| storage_err("download", &remote_path, source))?;

        let mut stream = reader
            .into_stream(..)
            .await
            .map_err(|source| storage_err("download", &remote_path, source))?;

        let mut file = File::create(&local_path)
            .await
            .map_err(|source| OpsError::LocalIo {
                path: local_path.clone(),
                source,
            })?;

        let mut total_bytes: u64 = 0;
        while let Some(buf) = stream
            .try_next()
            .await
            .map_err(|source| storage_err("download", &remote_path, source))?
        {
            for chunk in buf {
                file.write_all(&chunk)
                    .await
                    .map_err(|source| OpsError::LocalIo {
                        path: local_path.clone(),
                        source,
                    })?;
                total_bytes += chunk.len() as u64;
            }
        }

        file.flush().await.map_err(|source| OpsError::LocalIo {
            path: local_path.clone(),
            source,
        })?;

        tracing::debug!(bytes = total_bytes, "download complete");
        Ok(TransferSummary {
            local_path,
            remote_path,
            bytes: total_bytes,
        })
    }
    .instrument(span)
    .await
}

/// Deletes a remote object.
///
/// Checks existence via `stat` first so missing objects return
/// [`OpsError::RemoteNotFound`] unless `force` is `true`. Returns `true` if
/// an object was deleted, or `false` if it was already absent with `force`.
///
/// # Errors
///
/// Returns [`OpsError`] if the remote path is invalid, the object does not
/// exist (without `force`), or the delete call fails.
pub async fn delete_file(op: &Operator, remote: &str, force: bool) -> Result<bool, OpsError> {
    let remote_path = paths::normalize_remote_object_path(remote)?;
    let span = tracing::info_span!("delete_file", remote = %remote_path, force);

    async move {
        match op.stat(&remote_path).await {
            Ok(_) => {}
            Err(source) if source.kind() == ErrorKind::NotFound => {
                if force {
                    tracing::debug!("remote object already absent; skipping due to --force");
                    return Ok(false);
                }
                return Err(OpsError::RemoteNotFound { path: remote_path });
            }
            Err(source) => {
                return Err(storage_err("delete", remote_path, source));
            }
        }

        op.delete(&remote_path)
            .await
            .map_err(|source| storage_err("delete", remote_path, source))?;

        tracing::debug!("delete complete");
        Ok(true)
    }
    .instrument(span)
    .await
}
