//! Storage backend types, validated configuration models, discovery, TOML
//! parsing, and config file editing.

mod config_file;
pub mod discovery;
mod dropbox_config;
mod error;
pub mod gitignore;
mod redacted_storage_details;
mod redacted_storage_summary;
mod resolved_storage;
mod s3_config;
mod storage_config;
mod storage_kind;
mod storage_name;
mod storage_registry;
pub mod writer;

#[cfg(test)]
mod config_file_test;
#[cfg(test)]
mod gitignore_test;
#[cfg(test)]
mod redacted_storage_summary_test;
#[cfg(test)]
mod storage_name_test;
#[cfg(test)]
mod storage_registry_test;
#[cfg(test)]
mod writer_test;

pub use config_file::ConfigFile;
pub use dropbox_config::DropboxConfig;
pub use error::ConfigError;
pub use redacted_storage_details::RedactedStorageDetails;
pub use redacted_storage_summary::RedactedStorageSummary;
pub use resolved_storage::ResolvedStorage;
pub use s3_config::S3Config;
pub use storage_config::StorageConfig;
pub use storage_kind::StorageKind;
pub use storage_name::StorageName;
pub use storage_registry::StorageRegistry;
