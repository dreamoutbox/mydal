//! File CRUD operations (`list`, `upload`, `download`, `delete`) over OpenDAL.

mod error;
mod file_ops;
pub mod paths;
mod transfer_summary;

#[cfg(test)]
mod paths_test;

pub use error::OpsError;
pub use file_ops::{delete_file, download_file, list_files, upload_file};
pub use transfer_summary::TransferSummary;
