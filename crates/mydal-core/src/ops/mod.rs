//! File CRUD operations (`list`, `upload`, `download`, `delete`) over OpenDAL.

mod delete_target;
mod download_stream;
mod error;
mod file_ops;
pub mod paths;
mod remote_entry;
mod transfer_summary;

#[cfg(test)]
mod file_ops_test;
#[cfg(test)]
mod paths_test;

pub use delete_target::DeleteTarget;
pub use download_stream::{ByteChunkStream, DownloadStream};
pub use error::OpsError;
pub use file_ops::{
    check_connectivity, create_directory, delete_path, download_directory, download_file,
    download_path, list_entries, list_files, open_download_stream, stat_entry, upload_directory,
    upload_file, upload_path, upload_stream, verify_storage_connectivity,
};
pub use remote_entry::RemoteEntry;
pub use transfer_summary::TransferSummary;
