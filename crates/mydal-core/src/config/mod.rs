//! Storage backend types, validated configuration models, and TOML parsing.

mod config_file;
mod dropbox_config;
mod error;
mod s3_config;
mod storage_config;
mod storage_kind;
mod storage_name;

#[cfg(test)]
mod config_file_test;
#[cfg(test)]
mod storage_name_test;

pub use config_file::ConfigFile;
pub use dropbox_config::DropboxConfig;
pub use error::ConfigError;
pub use s3_config::S3Config;
pub use storage_config::StorageConfig;
pub use storage_kind::StorageKind;
pub use storage_name::StorageName;
