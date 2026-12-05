use std::process;

use anyhow::Error;
use mydal_core::config::ConfigError;
use mydal_core::dropbox::DropboxAuthError;
use mydal_core::operator::OperatorError;
use mydal_core::ops::OpsError;

/// Process exit codes returned by `mydal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AppExitCode {
    Success = 0,
    General = 1,
    Usage = 2,
    Config = 3,
    Storage = 4,
    Auth = 5,
}

impl AppExitCode {
    /// Classifies an `anyhow::Error` chain into a stable process exit code.
    #[must_use]
    pub fn from_error(err: &Error) -> Self {
        if err.downcast_ref::<clap::Error>().is_some() {
            return Self::Usage;
        }
        if err.downcast_ref::<DropboxAuthError>().is_some() {
            return Self::Auth;
        }
        if let Some(op_err) = err.downcast_ref::<OperatorError>() {
            return Self::from_operator_error(op_err);
        }
        if err.downcast_ref::<ConfigError>().is_some() {
            return Self::Config;
        }
        if let Some(ops_err) = err.downcast_ref::<OpsError>() {
            return match ops_err {
                OpsError::Operator(op_err) => Self::from_operator_error(op_err),
                _ => Self::Storage,
            };
        }

        let msg = err.to_string();
        if msg.starts_with("unknown storage ") {
            return Self::Config;
        }
        if msg.contains("only supported for Dropbox") {
            return Self::Usage;
        }

        Self::General
    }

    /// Converts this enum variant into a standard library [`process::ExitCode`].
    pub fn into_process_code(self) -> process::ExitCode {
        process::ExitCode::from(self as u8)
    }

    fn from_operator_error(op_err: &OperatorError) -> Self {
        match op_err {
            OperatorError::MissingRefreshToken { .. } => Self::Auth,
            OperatorError::EmptyField { .. } => Self::Config,
            OperatorError::Build { .. } => Self::Storage,
        }
    }
}
