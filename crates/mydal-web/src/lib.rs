//! Library modules for `mydal-web`, exposed so integration tests can assemble
//! and exercise the Topcoat router directly.

pub mod app_state;
pub mod archive;
pub mod auth;
pub mod config;
pub mod routes;
pub mod ui;
pub mod url_encode;

#[cfg(test)]
mod url_encode_test;
