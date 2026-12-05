//! Storage backend types, validated configuration models, discovery, and TOML parsing.

mod config_file;
pub mod discovery;
mod dropbox_config;
mod error;
mod resolved_storage;
mod s3_config;
mod storage_config;
mod storage_kind;
mod storage_name;
mod storage_registry;

#[cfg(test)]
mod config_file_test;
#[cfg(test)]
mod storage_name_test;
#[cfg(test)]
mod storage_registry_test;

pub use config_file::ConfigFile;
pub use dropbox_config::DropboxConfig;
pub use error::ConfigError;
pub use resolved_storage::ResolvedStorage;
pub use s3_config::S3Config;
pub use storage_config::StorageConfig;
pub use storage_kind::StorageKind;
pub use storage_name::StorageName;
pub use storage_registry::StorageRegistry;
