//! File CRUD operations (`list`, `upload`, `download`, `delete`) over OpenDAL.

mod delete_target;
mod error;
mod file_ops;
pub mod paths;
mod transfer_summary;

#[cfg(test)]
mod file_ops_test;
#[cfg(test)]
mod paths_test;

pub use delete_target::DeleteTarget;
pub use error::OpsError;
pub use file_ops::{
    check_connectivity, delete_path, download_directory, download_file, download_path, list_files,
    upload_directory, upload_file, upload_path, verify_storage_connectivity,
};
pub use transfer_summary::TransferSummary;
