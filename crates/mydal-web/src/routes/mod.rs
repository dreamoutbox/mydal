//! HTTP routes and Topcoat router assembly for `mydal-web`.

mod dashboard;
mod health;
mod login;
mod router;

#[cfg(test)]
mod router_test;

pub use router::build_router;
