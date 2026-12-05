use std::io;

use mydal_core::ops::OpsError;
use thiserror::Error;

/// Errors returned while assembling a temporary ZIP archive for bulk download.
#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("no files or directories selected")]
    EmptySelection,

    #[error("unsafe archive entry path '{path}': {reason}")]
    InvalidPath { path: String, reason: &'static str },

    #[error(transparent)]
    Ops(#[from] OpsError),

    #[error("failed to write temporary ZIP archive: {0}")]
    Io(#[from] io::Error),

    #[error("ZIP archive encoding failed: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("background ZIP writer task terminated unexpectedly: {0}")]
    Worker(String),
}
