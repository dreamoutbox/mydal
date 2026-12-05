use std::path::PathBuf;

/// Summary returned after a successful upload or download transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferSummary {
    pub local_path: PathBuf,
    pub remote_path: String,
    pub bytes: u64,
}
