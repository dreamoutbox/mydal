//! OpenDAL operator construction from validated storage configurations.

mod error;
mod factory;

#[cfg(test)]
mod factory_test;

pub use error::OperatorError;
pub use factory::build_operator;
