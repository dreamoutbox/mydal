//! Core library for `mydal`: storage configuration, OpenDAL operator creation,
//! and file operations.

pub mod config;
pub mod dropbox;
pub mod manager;
pub mod operator;
pub mod ops;

pub use opendal::Operator;

/// Application name used for config file naming and diagnostics.
pub const APP_NAME: &str = "mydal";

#[cfg(test)]
mod lib_test;
