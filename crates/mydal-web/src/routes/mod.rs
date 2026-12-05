//! HTTP routes and Topcoat router assembly for `mydal-web`.

mod dashboard;
mod dropbox_auth;
mod file_format;
mod files;
mod health;
mod login;
mod router;
mod storages;

#[cfg(test)]
mod file_format_test;
#[cfg(test)]
mod router_test;
#[cfg(test)]
mod storages_test;

pub use router::build_router;
