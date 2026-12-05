use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::operator::OperatorError;

/// Errors returned by storage file operations.
#[derive(Debug, Error)]
pub enum OpsError {
    #[error(transparent)]
    Operator(#[from] OperatorError),

    #[error("invalid local path '{path}': {reason}")]
    InvalidLocalPath { path: PathBuf, reason: &'static str },

    #[error("invalid remote path '{path}': {reason}")]
    InvalidRemotePath { path: String, reason: &'static str },

    #[error("local file '{path}' already exists; pass --force to overwrite")]
    LocalFileExists { path: PathBuf },

    #[error("remote object '{path}' does not exist")]
    RemoteNotFound { path: String },

    #[error("local I/O error for '{path}': {source}")]
    LocalIo { path: PathBuf, source: io::Error },

    #[error("input stream failed while uploading '{path}': {message}")]
    StreamInput { path: String, message: String },

    #[error("upload for '{path}' exceeds single-shot backend limit of {max_bytes} bytes")]
    OneShotSizeLimit { path: String, max_bytes: u64 },

    #[error("storage {operation} failed for '{path}': {source}")]
    Storage {
        operation: &'static str,
        path: String,
        source: Box<opendal::Error>,
    },
}
