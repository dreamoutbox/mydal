use std::fmt;
use std::path::{Path, PathBuf};

use bytes::Bytes;
use futures::stream::{self, Stream};
use futures::{StreamExt, TryStreamExt};
use opendal::{Buffer, ErrorKind, Operator};
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::Instrument;

use crate::config::{StorageConfig, StorageName};
use crate::operator::build_operator;
use crate::ops::paths;
use crate::ops::{DeleteTarget, DownloadStream, OpsError, RemoteEntry, TransferSummary};

/// Streaming transfer chunk size (256 KiB) for local file reads.
const TRANSFER_CHUNK_SIZE: usize = 256 * 1024;

/// Multipart upload chunk buffer size (8 MiB) for streaming uploads.
///
/// Supports uploads up to ~80 GiB on S3 under the 10,000-part limit while
/// keeping per-upload memory overhead bounded.
const MULTIPART_UPLOAD_CHUNK_SIZE: usize = 8 * 1024 * 1024;

/// Default maximum buffered size (150 MiB) for backends whose OpenDAL writer
/// only supports single-shot uploads (such as Dropbox `OneShotWriter`).
const ONE_SHOT_UPLOAD_MAX_BYTES: u64 = 150 * 1024 * 1024;

fn one_shot_upload_limit(op: &Operator) -> u64 {
    op.info()
        .capability()
        .write_total_max_size
        .and_then(|limit| u64::try_from(limit).ok())
        .unwrap_or(ONE_SHOT_UPLOAD_MAX_BYTES)
}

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

/// Verifies connectivity and credentials against the configured storage.
///
/// # Errors
///
/// Returns [`OpsError::Storage`] if OpenDAL's connectivity check fails.
pub async fn check_connectivity(op: &Operator) -> Result<(), OpsError> {
    let span = tracing::info_span!("check_connectivity", scheme = op.info().scheme());

    async move {
        op.check()
            .await
            .map_err(|source| storage_err("check", "/", source))?;
        tracing::debug!("connectivity check succeeded");
        Ok(())
    }
    .instrument(span)
    .await
}

/// Builds an OpenDAL operator for `name` and verifies connectivity without
/// writing to stdout.
///
/// # Errors
///
/// Returns [`OpsError::Operator`] if the operator cannot be built, or
/// [`OpsError::Storage`] if the remote connectivity check fails.
pub async fn verify_storage_connectivity(
    name: &StorageName,
    config: &StorageConfig,
) -> Result<(), OpsError> {
    let op = build_operator(name, config)?;
    check_connectivity(&op).await
}

/// Lists entries under `remote` with metadata (directories ending in `/`),
/// sorted lexicographically by path.
///
/// # Errors
///
/// Returns [`OpsError::Storage`] if OpenDAL fails to list the remote prefix.
pub async fn list_entries(
    op: &Operator,
    remote: &str,
    recursive: bool,
) -> Result<Vec<RemoteEntry>, OpsError> {
    let prefix = paths::normalize_list_prefix(remote);
    let span = tracing::info_span!("list_entries", %prefix, recursive);

    async move {
        let results = list_remote_entry_items(op, &prefix, recursive, false, "list").await?;
        tracing::debug!(count = results.len(), "listed entries");
        Ok(results)
    }
    .instrument(span)
    .await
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
    let entries = list_entries(op, remote, recursive).await?;
    Ok(entries.into_iter().map(|entry| entry.path).collect())
}

/// Returns metadata for a single remote object or directory path.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is empty,
/// [`OpsError::RemoteNotFound`] if the path does not exist, or
/// [`OpsError::Storage`] on backend failure.
pub async fn stat_entry(op: &Operator, remote: &str) -> Result<RemoteEntry, OpsError> {
    let normalized = if remote.ends_with('/') {
        paths::normalize_list_prefix(remote)
    } else {
        paths::normalize_remote_object_path(remote)?
    };
    let span = tracing::info_span!("stat_entry", path = %normalized);

    async move {
        let meta = op.stat(&normalized).await.map_err(|source| {
            if source.kind() == ErrorKind::NotFound {
                OpsError::RemoteNotFound {
                    path: normalized.clone(),
                }
            } else {
                storage_err("stat", &normalized, source)
            }
        })?;
        Ok(RemoteEntry::from_metadata(normalized, &meta))
    }
    .instrument(span)
    .await
}

/// Creates a remote directory marker at `remote` (refusing empty or root `/`).
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] for invalid/root paths or
/// [`OpsError::Storage`] if OpenDAL fails to create the directory.
pub async fn create_directory(op: &Operator, remote: &str) -> Result<(), OpsError> {
    let dir_path = paths::normalize_directory_path(remote)?;
    let span = tracing::info_span!("create_directory", path = %dir_path);

    async move {
        op.create_dir(&dir_path)
            .await
            .map_err(|source| storage_err("create_dir", &dir_path, source))?;
        tracing::debug!("directory created");
        Ok(())
    }
    .instrument(span)
    .await
}

/// Streams chunks from `input` directly into a remote object at `remote`,
/// overwriting any existing object and returning the total number of bytes
/// written.
///
/// Configures OpenDAL's multipart chunk buffer (`8 MiB`) on backends that
/// support multipart uploads so large uploads (up to 10 GiB+) stay within S3's
/// part-count limits and bounded memory.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is invalid,
/// [`OpsError::StreamInput`] if `input` yields an error (after best-effort
/// writer abort), or [`OpsError::Storage`] if writing or committing fails.
pub async fn upload_stream<S, E>(op: &Operator, remote: &str, input: S) -> Result<u64, OpsError>
where
    S: Stream<Item = Result<Bytes, E>> + Send,
    E: fmt::Display,
{
    let remote_path = paths::normalize_remote_object_path(remote)?;
    let span = tracing::info_span!("upload_stream", remote = %remote_path);

    async move {
        if !op.info().capability().write_can_multi {
            let limit = one_shot_upload_limit(op);
            return upload_stream_one_shot(op, &remote_path, input, limit).await;
        }

        let mut writer = op
            .writer_with(&remote_path)
            .chunk(MULTIPART_UPLOAD_CHUNK_SIZE)
            .await
            .map_err(|source| storage_err("upload", &remote_path, source))?;

        futures::pin_mut!(input);
        let mut total_bytes: u64 = 0;

        while let Some(item) = input.next().await {
            let chunk = match item {
                Ok(bytes) => bytes,
                Err(err) => {
                    // Best-effort abort of incomplete upload when upstream stream fails.
                    let _ = writer.abort().await;
                    return Err(OpsError::StreamInput {
                        path: remote_path,
                        message: err.to_string(),
                    });
                }
            };
            if chunk.is_empty() {
                continue;
            }
            let chunk_len = chunk.len() as u64;
            if let Err(source) = writer.write(chunk).await {
                // Best-effort abort before returning the storage write error.
                let _ = writer.abort().await;
                return Err(storage_err("upload", remote_path, source));
            }
            total_bytes += chunk_len;
        }

        writer
            .close()
            .await
            .map_err(|source| storage_err("upload", &remote_path, source))?;

        tracing::debug!(bytes = total_bytes, "stream upload complete");
        Ok(total_bytes)
    }
    .instrument(span)
    .await
}

/// Buffers stream chunks and writes them in a single `op.write` call for
/// backends without multipart support (such as OpenDAL's Dropbox
/// `OneShotWriter`).
pub(crate) async fn upload_stream_one_shot<S, E>(
    op: &Operator,
    remote_path: &str,
    input: S,
    max_bytes: u64,
) -> Result<u64, OpsError>
where
    S: Stream<Item = Result<Bytes, E>> + Send,
    E: fmt::Display,
{
    futures::pin_mut!(input);
    let mut chunks = Vec::new();
    let mut total_bytes: u64 = 0;

    while let Some(item) = input.next().await {
        let chunk = item.map_err(|err| OpsError::StreamInput {
            path: remote_path.to_owned(),
            message: err.to_string(),
        })?;
        if chunk.is_empty() {
            continue;
        }
        let next_total = total_bytes.saturating_add(chunk.len() as u64);
        if next_total > max_bytes {
            return Err(OpsError::OneShotSizeLimit {
                path: remote_path.to_owned(),
                max_bytes,
            });
        }
        chunks.push(chunk);
        total_bytes = next_total;
    }

    let buffer = Buffer::from(chunks);
    op.write(remote_path, buffer)
        .await
        .map_err(|source| storage_err("upload", remote_path, source))?;

    tracing::debug!(bytes = total_bytes, "one-shot stream upload complete");
    Ok(total_bytes)
}

/// Opens a remote file for streaming download without writing to local disk,
/// returning its [`RemoteEntry`] metadata and an async chunk stream.
///
/// # Errors
///
/// Returns [`OpsError::InvalidRemotePath`] if `remote` is invalid or points to
/// a directory, [`OpsError::RemoteNotFound`] if the object does not exist, or
/// [`OpsError::Storage`] on backend failure.
pub async fn open_download_stream(op: &Operator, remote: &str) -> Result<DownloadStream, OpsError> {
    let remote_path = paths::normalize_remote_object_path(remote)?;
    let span = tracing::info_span!("open_download_stream", remote = %remote_path);

    async move {
        let meta = op.stat(&remote_path).await.map_err(|source| {
            if source.kind() == ErrorKind::NotFound {
                OpsError::RemoteNotFound {
                    path: remote_path.clone(),
                }
            } else {
                storage_err("download", &remote_path, source)
            }
        })?;

        if meta.is_dir() {
            return Err(OpsError::InvalidRemotePath {
                path: remote_path,
                reason: "expected a file path, not a directory",
            });
        }

        let entry = RemoteEntry::from_metadata(remote_path.clone(), &meta);
        let reader = op
            .reader(&remote_path)
            .await
            .map_err(|source| storage_err("download", &remote_path, source))?;

        let raw_stream = reader
            .into_stream(..)
            .await
            .map_err(|source| storage_err("download", &remote_path, source))?;

        let path_for_err = remote_path;
        let byte_stream = raw_stream
            .map_err(move |source| storage_err("download", path_for_err.clone(), source))
            .map(|buf_result| match buf_result {
                Ok(buf) => stream::iter(Iterator::map(buf.into_iter(), Ok)).boxed(),
                Err(err) => stream::once(async move { Err(err) }).boxed(),
            })
            .flatten()
            .boxed();

        Ok(DownloadStream {
            entry,
            stream: byte_stream,
        })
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

        if !op.info().capability().write_can_multi {
            let max_bytes = one_shot_upload_limit(op);
            if meta.len() > max_bytes {
                return Err(OpsError::OneShotSizeLimit {
                    path: remote_path,
                    max_bytes,
                });
            }
            let payload = fs::read(local).await.map_err(|source| OpsError::LocalIo {
                path: local.to_path_buf(),
                source,
            })?;
            let total_bytes = payload.len() as u64;
            op.write(&remote_path, payload)
                .await
                .map_err(|source| storage_err("upload", &remote_path, source))?;
            tracing::debug!(bytes = total_bytes, "one-shot file upload complete");
            return Ok(TransferSummary {
                local_path: local.to_path_buf(),
                remote_path,
                bytes: total_bytes,
            });
        }

        let mut file = File::open(local)
            .await
            .map_err(|source| OpsError::LocalIo {
                path: local.to_path_buf(),
                source,
            })?;

        let mut writer = op
            .writer_with(&remote_path)
            .chunk(MULTIPART_UPLOAD_CHUNK_SIZE)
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

/// Uploads a local file or recursively uploads a local directory to remote
/// storage, returning one [`TransferSummary`] per uploaded file.
///
/// # Errors
///
/// Returns [`OpsError`] if `local` cannot be inspected, is neither a regular
/// file nor a directory, or any individual file upload fails.
pub async fn upload_path(
    op: &Operator,
    local: &Path,
    remote: &str,
) -> Result<Vec<TransferSummary>, OpsError> {
    let meta = fs::metadata(local)
        .await
        .map_err(|source| OpsError::LocalIo {
            path: local.to_path_buf(),
            source,
        })?;

    if meta.is_file() {
        let summary = upload_file(op, local, remote).await?;
        return Ok(vec![summary]);
    }

    if meta.is_dir() {
        return upload_directory(op, local, remote).await;
    }

    Err(OpsError::InvalidLocalPath {
        path: local.to_path_buf(),
        reason: "source path is neither a regular file nor a directory",
    })
}

/// Recursively uploads all regular files under `local_dir` to `remote_dir`.
///
/// Each file's relative path beneath `local_dir` is preserved under
/// `remote_dir` using `/` separators.
///
/// # Errors
///
/// Returns [`OpsError`] if directory traversal fails, a path is invalid, or
/// uploading any file fails.
pub async fn upload_directory(
    op: &Operator,
    local_dir: &Path,
    remote_dir: &str,
) -> Result<Vec<TransferSummary>, OpsError> {
    let span = tracing::info_span!(
        "upload_directory",
        local = %local_dir.display(),
        remote = %remote_dir
    );

    async move {
        let files = collect_directory_files(local_dir).await?;
        let mut summaries = Vec::with_capacity(files.len());

        for (file_path, relative_path) in files {
            let remote_path = paths::join_remote_dir_path(remote_dir, &relative_path)?;
            let summary = upload_file(op, &file_path, &remote_path).await?;
            summaries.push(summary);
        }

        tracing::debug!(files = summaries.len(), "directory upload complete");
        Ok(summaries)
    }
    .instrument(span)
    .await
}

/// Iteratively collects all regular files under `root`, returning sorted
/// `(file_path, relative_path)` pairs.
pub(crate) async fn collect_directory_files(
    root: &Path,
) -> Result<Vec<(PathBuf, PathBuf)>, OpsError> {
    let mut stack = vec![root.to_path_buf()];
    let mut files = Vec::new();

    while let Some(dir) = stack.pop() {
        let mut entries = fs::read_dir(&dir)
            .await
            .map_err(|source| OpsError::LocalIo {
                path: dir.clone(),
                source,
            })?;

        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|source| OpsError::LocalIo {
                path: dir.clone(),
                source,
            })?
        {
            let path = entry.path();
            let file_type = entry
                .file_type()
                .await
                .map_err(|source| OpsError::LocalIo {
                    path: path.clone(),
                    source,
                })?;

            if file_type.is_dir() {
                stack.push(path);
            } else if file_type.is_file() {
                let relative = path
                    .strip_prefix(root)
                    .map_err(|_| OpsError::InvalidLocalPath {
                        path: path.clone(),
                        reason: "failed to compute relative path within source directory",
                    })?
                    .to_path_buf();
                files.push((path, relative));
            }
        }
    }

    files.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(files)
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

/// Downloads a remote file or recursively downloads a remote directory to
/// local disk, returning one [`TransferSummary`] per downloaded file.
///
/// Refuses to overwrite existing local files unless `force` is `true`.
///
/// # Errors
///
/// Returns [`OpsError`] if the remote path does not exist, a target local file
/// already exists (without `force`), or any transfer fails.
pub async fn download_path(
    op: &Operator,
    remote: &str,
    local: &Path,
    force: bool,
) -> Result<Vec<TransferSummary>, OpsError> {
    if remote.is_empty() {
        return Err(OpsError::InvalidRemotePath {
            path: remote.to_owned(),
            reason: "remote path must not be empty",
        });
    }

    if remote.ends_with('/') {
        return download_directory(op, remote, local, force).await;
    }

    let normalized = paths::normalize_remote_object_path(remote)?;
    match op.stat(&normalized).await {
        Ok(meta) if meta.is_dir() => {
            let prefix = format!("{normalized}/");
            download_directory(op, &prefix, local, force).await
        }
        Ok(_) => {
            let summary = download_file(op, &normalized, local, force).await?;
            Ok(vec![summary])
        }
        Err(source) if source.kind() == ErrorKind::NotFound => {
            let prefix = format!("{normalized}/");
            let entries = list_remote_files_recursive(op, &prefix).await?;
            if entries.is_empty() {
                return Err(OpsError::RemoteNotFound { path: normalized });
            }
            download_directory_entries(op, &prefix, &entries, local, force).await
        }
        Err(source) => Err(storage_err("download", normalized, source)),
    }
}

/// Recursively downloads all files under `remote_dir` into `local_dir`,
/// preserving relative subdirectory structure.
///
/// # Errors
///
/// Returns [`OpsError`] if `local_dir` exists as a regular file, `remote_dir`
/// does not exist, any target file already exists (without `force`), or a
/// download fails.
pub async fn download_directory(
    op: &Operator,
    remote_dir: &str,
    local_dir: &Path,
    force: bool,
) -> Result<Vec<TransferSummary>, OpsError> {
    let prefix = paths::normalize_list_prefix(remote_dir);
    let span = tracing::info_span!(
        "download_directory",
        remote = %prefix,
        local = %local_dir.display(),
        force
    );

    async move {
        let entries = list_remote_files_recursive(op, &prefix).await?;
        if entries.is_empty() && !prefix.is_empty() && !remote_prefix_exists(op, &prefix).await? {
            return Err(OpsError::RemoteNotFound { path: prefix });
        }

        download_directory_entries(op, &prefix, &entries, local_dir, force).await
    }
    .instrument(span)
    .await
}

async fn download_directory_entries(
    op: &Operator,
    prefix: &str,
    entries: &[String],
    local_dir: &Path,
    force: bool,
) -> Result<Vec<TransferSummary>, OpsError> {
    if local_dir.exists() && !local_dir.is_dir() {
        return Err(OpsError::InvalidLocalPath {
            path: local_dir.to_path_buf(),
            reason: "destination path exists and is not a directory",
        });
    }

    let mut plan = Vec::with_capacity(entries.len());
    for remote_entry in entries {
        let dest_path = paths::resolve_download_dir_entry_path(prefix, remote_entry, local_dir)?;
        if !force && dest_path.exists() {
            return Err(OpsError::LocalFileExists { path: dest_path });
        }
        plan.push((remote_entry.as_str(), dest_path));
    }

    fs::create_dir_all(local_dir)
        .await
        .map_err(|source| OpsError::LocalIo {
            path: local_dir.to_path_buf(),
            source,
        })?;

    let mut summaries = Vec::with_capacity(plan.len());
    for (remote_entry, dest_path) in plan {
        if let Some(parent) = dest_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .await
                .map_err(|source| OpsError::LocalIo {
                    path: parent.to_path_buf(),
                    source,
                })?;
        }
        let summary = download_file(op, remote_entry, &dest_path, force).await?;
        summaries.push(summary);
    }

    tracing::debug!(files = summaries.len(), "directory download complete");
    Ok(summaries)
}

async fn list_remote_files_recursive(op: &Operator, prefix: &str) -> Result<Vec<String>, OpsError> {
    let entries = list_remote_entry_items(op, prefix, true, true, "download").await?;
    Ok(entries.into_iter().map(|entry| entry.path).collect())
}

/// Lists remote entries under `prefix`, working around `opendal-service-dropbox`
/// returning bare basenames (`entry.name`) instead of full paths by traversing
/// directories level-by-level when the backend scheme is `"dropbox"`.
async fn list_remote_entry_items(
    op: &Operator,
    prefix: &str,
    recursive: bool,
    files_only: bool,
    operation: &'static str,
) -> Result<Vec<RemoteEntry>, OpsError> {
    if op.info().scheme() == "dropbox" {
        return list_dropbox_entry_items(op, prefix, recursive, files_only, operation).await;
    }

    let mut lister = op
        .lister_with(prefix)
        .recursive(recursive)
        .await
        .map_err(|source| storage_err(operation, prefix, source))?;

    let mut results = Vec::new();
    while let Some(entry) = lister
        .try_next()
        .await
        .map_err(|source| storage_err(operation, prefix, source))?
    {
        let entry_path = entry.path();
        if entry_path.is_empty() || entry_path == prefix {
            continue;
        }
        let meta = entry.metadata();
        let is_dir = meta.is_dir() || entry_path.ends_with('/');
        if is_dir && files_only {
            continue;
        }
        results.push(RemoteEntry::from_metadata(entry_path.to_owned(), meta));
    }

    results.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(results)
}

async fn list_dropbox_entry_items(
    op: &Operator,
    prefix: &str,
    recursive: bool,
    files_only: bool,
    operation: &'static str,
) -> Result<Vec<RemoteEntry>, OpsError> {
    let mut stack = vec![prefix.to_owned()];
    let mut results = Vec::new();

    while let Some(current_dir) = stack.pop() {
        let mut lister = op
            .lister_with(&current_dir)
            .recursive(false)
            .await
            .map_err(|source| storage_err(operation, &current_dir, source))?;

        while let Some(entry) = lister
            .try_next()
            .await
            .map_err(|source| storage_err(operation, &current_dir, source))?
        {
            let raw_name = entry.path();
            if raw_name.is_empty() {
                continue;
            }

            let meta = entry.metadata();
            let is_dir = meta.is_dir() || raw_name.ends_with('/');
            let mut full_path = paths::join_listed_child(&current_dir, raw_name);
            if is_dir && !full_path.ends_with('/') {
                full_path.push('/');
            }

            if is_dir {
                if recursive && !files_only {
                    // Needed in both the traversal stack and the returned listing.
                    stack.push(full_path.clone());
                    results.push(RemoteEntry::from_metadata(full_path, meta));
                } else if recursive {
                    stack.push(full_path);
                } else if !files_only {
                    results.push(RemoteEntry::from_metadata(full_path, meta));
                }
            } else {
                results.push(RemoteEntry::from_metadata(full_path, meta));
            }
        }
    }

    results.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(results)
}

/// Deletes a remote file or recursively deletes a remote directory.
///
/// Refuses to delete the storage root (`"/"`). When `remote` ends with `/` or
/// resolves to a directory prefix, all nested objects beneath it are removed
/// via `Operator::delete_with(...).recursive(true)`. Returns `true` if
/// anything was deleted, or `false` if the target was already absent with
/// `force`.
///
/// # Errors
///
/// Returns [`OpsError`] if the remote path is invalid, nothing exists at the
/// target (without `force`), or the delete call fails.
pub async fn delete_path(op: &Operator, remote: &str, force: bool) -> Result<bool, OpsError> {
    let target = paths::normalize_delete_target(remote)?;
    let span = tracing::info_span!("delete_path", ?target, force);

    async move {
        match target {
            DeleteTarget::Directory(prefix) => delete_directory_prefix(op, &prefix, force).await,
            DeleteTarget::Path(path) => match op.stat(&path).await {
                Ok(meta) if meta.is_dir() => {
                    let prefix = format!("{path}/");
                    op.delete_with(&prefix)
                        .recursive(true)
                        .await
                        .map_err(|source| storage_err("delete", prefix, source))?;
                    tracing::debug!("directory delete complete");
                    Ok(true)
                }
                Ok(_) => {
                    op.delete(&path)
                        .await
                        .map_err(|source| storage_err("delete", path, source))?;
                    tracing::debug!("file delete complete");
                    Ok(true)
                }
                Err(source) if source.kind() == ErrorKind::NotFound => {
                    let prefix = format!("{path}/");
                    if remote_prefix_exists(op, &prefix).await? {
                        op.delete_with(&prefix)
                            .recursive(true)
                            .await
                            .map_err(|err| storage_err("delete", prefix, err))?;
                        tracing::debug!("virtual directory delete complete");
                        return Ok(true);
                    }
                    if force {
                        tracing::debug!("remote target already absent; skipping due to --force");
                        return Ok(false);
                    }
                    Err(OpsError::RemoteNotFound { path })
                }
                Err(source) => Err(storage_err("delete", path, source)),
            },
        }
    }
    .instrument(span)
    .await
}

async fn delete_directory_prefix(
    op: &Operator,
    prefix: &str,
    force: bool,
) -> Result<bool, OpsError> {
    if !remote_prefix_exists(op, prefix).await? {
        if force {
            tracing::debug!("remote directory already absent; skipping due to --force");
            return Ok(false);
        }
        return Err(OpsError::RemoteNotFound {
            path: prefix.to_owned(),
        });
    }

    op.delete_with(prefix)
        .recursive(true)
        .await
        .map_err(|source| storage_err("delete", prefix, source))?;
    tracing::debug!("directory delete complete");
    Ok(true)
}

async fn remote_prefix_exists(op: &Operator, prefix: &str) -> Result<bool, OpsError> {
    match op.stat(prefix).await {
        Ok(_) => return Ok(true),
        Err(source) if source.kind() == ErrorKind::NotFound => {}
        Err(source) => return Err(storage_err("delete", prefix, source)),
    }

    let mut lister = op
        .lister_with(prefix)
        .recursive(true)
        .limit(1)
        .await
        .map_err(|source| storage_err("delete", prefix, source))?;

    let first = lister
        .try_next()
        .await
        .map_err(|source| storage_err("delete", prefix, source))?;
    Ok(first.is_some())
}
