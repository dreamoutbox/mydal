use std::collections::BTreeSet;
use std::fs::File as StdFile;
use std::io::{BufWriter, Write as _};
use std::path::PathBuf;

use bytes::Bytes;
use futures::{StreamExt, TryStreamExt, stream};
use mydal_core::Operator;
use mydal_core::ops::paths;
use mydal_core::ops::{self, ByteChunkStream, OpsError};
use tempfile::TempDir;
use tokio::fs::{self, File};
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::archive::{ArchiveError, ZipDownload};

const ZIP_STREAM_READ_CHUNK_SIZE: usize = 256 * 1024;
const ZIP_CHANNEL_CAPACITY: usize = 8;

enum ArchiveEntry {
    Directory(String),
    File {
        remote_path: String,
        archive_path: String,
    },
}

enum ZipWriteCommand {
    StartDirectory(String),
    StartFile(String),
    Chunk(Bytes),
    Finish,
}

/// Expands `targets` (files and/or directories ending in `/`), streams their
/// contents from `op` into a temporary `.zip` file on disk, and returns a
/// [`ZipDownload`] whose stream owns the [`TempDir`] so it is cleaned up
/// automatically when streaming completes or is cancelled.
///
/// # Errors
///
/// Returns [`ArchiveError`] if `targets` is empty, any target path contains
/// unsafe segments, reading from remote storage fails, or writing the
/// temporary archive fails.
pub async fn build_zip_archive(
    op: &Operator,
    storage_name: &str,
    current_prefix: &str,
    targets: &[String],
) -> Result<ZipDownload, ArchiveError> {
    let entries = expand_targets(op, current_prefix, targets).await?;
    if entries.is_empty() {
        return Err(ArchiveError::EmptySelection);
    }

    let temp_dir = TempDir::new()?;
    let zip_path = temp_dir.path().join("archive.zip");

    let (tx, rx) = mpsc::channel::<ZipWriteCommand>(ZIP_CHANNEL_CAPACITY);
    let worker_path = zip_path.clone();
    let worker = tokio::task::spawn_blocking(move || run_zip_writer(worker_path, rx));

    for entry in entries {
        match entry {
            ArchiveEntry::Directory(dir_path) => {
                send_command(&tx, ZipWriteCommand::StartDirectory(dir_path)).await?;
            }
            ArchiveEntry::File {
                remote_path,
                archive_path,
            } => {
                let mut dl = ops::open_download_stream(op, &remote_path).await?;
                send_command(&tx, ZipWriteCommand::StartFile(archive_path)).await?;
                while let Some(chunk) = dl.stream.try_next().await? {
                    if !chunk.is_empty() {
                        send_command(&tx, ZipWriteCommand::Chunk(chunk)).await?;
                    }
                }
            }
        }
    }

    send_command(&tx, ZipWriteCommand::Finish).await?;
    drop(tx);

    worker
        .await
        .map_err(|err| ArchiveError::Worker(err.to_string()))??;

    let size = fs::metadata(&zip_path).await?.len();
    let file = File::open(&zip_path).await?;
    let stream = open_temp_file_stream(file, temp_dir, zip_path);
    let file_name = archive_file_name(storage_name, current_prefix, targets);

    Ok(ZipDownload {
        file_name,
        size,
        stream,
    })
}

/// Computes a safe download filename (`<name>.zip`) for the selected targets.
#[must_use]
pub fn archive_file_name(storage_name: &str, current_prefix: &str, targets: &[String]) -> String {
    if targets.len() == 1
        && targets[0].ends_with('/')
        && let Some(segment) = targets[0].trim_matches('/').rsplit('/').next()
        && !segment.is_empty()
    {
        return format!("{segment}.zip");
    }

    let trimmed_prefix = current_prefix.trim_matches('/');
    if !trimmed_prefix.is_empty()
        && let Some(segment) = trimmed_prefix.rsplit('/').next()
        && !segment.is_empty()
    {
        return format!("{segment}.zip");
    }

    format!("{storage_name}-files.zip")
}

async fn expand_targets(
    op: &Operator,
    current_prefix: &str,
    targets: &[String],
) -> Result<Vec<ArchiveEntry>, ArchiveError> {
    let normalized_prefix = paths::normalize_list_prefix(current_prefix);
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();

    for raw_target in targets {
        let trimmed = raw_target.trim();
        if trimmed.is_empty() {
            continue;
        }

        if trimmed.ends_with('/') {
            let dir_prefix = paths::normalize_directory_path(trimmed)?;
            let dir_archive = relative_archive_path(&normalized_prefix, &dir_prefix, true)?;
            let listed = ops::list_entries(op, &dir_prefix, true).await?;

            if listed.is_empty() {
                if seen.insert(dir_archive.clone()) {
                    entries.push(ArchiveEntry::Directory(dir_archive));
                }
                continue;
            }

            let mut added_any = false;
            for item in listed {
                let archive_path =
                    relative_archive_path(&normalized_prefix, &item.path, item.is_dir)?;
                if !seen.insert(archive_path.clone()) {
                    continue;
                }
                added_any = true;
                if item.is_dir {
                    entries.push(ArchiveEntry::Directory(archive_path));
                } else {
                    entries.push(ArchiveEntry::File {
                        remote_path: item.path,
                        archive_path,
                    });
                }
            }

            if !added_any && seen.insert(dir_archive.clone()) {
                entries.push(ArchiveEntry::Directory(dir_archive));
            }
        } else {
            let remote_path = paths::normalize_remote_object_path(trimmed)?;
            let archive_path = relative_archive_path(&normalized_prefix, &remote_path, false)?;
            if seen.insert(archive_path.clone()) {
                entries.push(ArchiveEntry::File {
                    remote_path,
                    archive_path,
                });
            }
        }
    }

    Ok(entries)
}

fn relative_archive_path(
    normalized_prefix: &str,
    entry_path: &str,
    is_dir: bool,
) -> Result<String, ArchiveError> {
    let trimmed = entry_path.trim_start_matches('/');
    let stripped = if normalized_prefix.is_empty() {
        trimmed
    } else {
        trimmed.strip_prefix(normalized_prefix).unwrap_or(trimmed)
    };

    let mut clean_segments = Vec::new();
    for segment in stripped.trim_matches('/').split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." || segment.contains('\\') || segment.chars().any(char::is_control) {
            return Err(ArchiveError::InvalidPath {
                path: entry_path.to_owned(),
                reason: "contains unsafe path segment",
            });
        }
        clean_segments.push(segment);
    }

    if clean_segments.is_empty() {
        return Err(ArchiveError::InvalidPath {
            path: entry_path.to_owned(),
            reason: "entry has no relative archive path",
        });
    }

    let joined = clean_segments.join("/");
    if is_dir {
        Ok(format!("{joined}/"))
    } else {
        Ok(joined)
    }
}

async fn send_command(
    tx: &mpsc::Sender<ZipWriteCommand>,
    cmd: ZipWriteCommand,
) -> Result<(), ArchiveError> {
    tx.send(cmd)
        .await
        .map_err(|_| ArchiveError::Worker("ZIP writer channel closed early".to_owned()))
}

fn run_zip_writer(
    zip_path: PathBuf,
    mut rx: mpsc::Receiver<ZipWriteCommand>,
) -> Result<(), ArchiveError> {
    let file = StdFile::create(&zip_path)?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    while let Some(cmd) = rx.blocking_recv() {
        match cmd {
            ZipWriteCommand::StartDirectory(dir_path) => {
                zip.add_directory(dir_path, options)?;
            }
            ZipWriteCommand::StartFile(file_path) => {
                zip.start_file(file_path, options)?;
            }
            ZipWriteCommand::Chunk(bytes) => {
                zip.write_all(&bytes)?;
            }
            ZipWriteCommand::Finish => {
                let mut writer = zip.finish()?;
                writer.flush()?;
                return Ok(());
            }
        }
    }

    Err(ArchiveError::Worker(
        "ZIP writer finished without receiving Finish command".to_owned(),
    ))
}

fn open_temp_file_stream(file: File, temp_dir: TempDir, zip_path: PathBuf) -> ByteChunkStream {
    let state = (
        file,
        temp_dir,
        zip_path,
        vec![0u8; ZIP_STREAM_READ_CHUNK_SIZE],
    );
    stream::try_unfold(
        state,
        |(mut file, temp_dir, zip_path, mut buf)| async move {
            let read_len = file
                .read(&mut buf)
                .await
                .map_err(|source| OpsError::LocalIo {
                    path: zip_path.clone(),
                    source,
                })?;
            if read_len == 0 {
                // Returning None drops `temp_dir`, deleting the temp directory and archive.
                return Ok(None);
            }
            let chunk = Bytes::copy_from_slice(&buf[..read_len]);
            Ok(Some((chunk, (file, temp_dir, zip_path, buf))))
        },
    )
    .boxed()
}
