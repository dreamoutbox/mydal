//! Temporary ZIP archive builder for bulk file and directory downloads.

mod error;
mod zip_archive;
mod zip_download;

#[cfg(test)]
mod zip_archive_test;

pub use error::ArchiveError;
pub use zip_archive::{archive_file_name, build_zip_archive};
pub use zip_download::ZipDownload;
