use std::path::PathBuf;

use anyhow::{Error, anyhow};
use mydal_core::config::ConfigError;
use mydal_core::dropbox::DropboxAuthError;
use mydal_core::operator::OperatorError;
use mydal_core::ops::OpsError;

use crate::exit_code::AppExitCode;

#[test]
fn maps_errors_to_distinct_exit_codes() {
    let cfg_err: Error = ConfigError::InvalidStorageName {
        name: "Bad".to_owned(),
        reason: "invalid",
    }
    .into();
    assert_eq!(AppExitCode::from_error(&cfg_err), AppExitCode::Config);

    let unknown_storage = anyhow!("unknown storage 'nope'.\nNo storages configured.");
    assert_eq!(
        AppExitCode::from_error(&unknown_storage),
        AppExitCode::Config
    );

    let auth_err: Error = DropboxAuthError::MissingRefreshToken.into();
    assert_eq!(AppExitCode::from_error(&auth_err), AppExitCode::Auth);

    let missing_token: Error = OperatorError::MissingRefreshToken {
        storage: "mydropbox".to_owned(),
    }
    .into();
    assert_eq!(AppExitCode::from_error(&missing_token), AppExitCode::Auth);

    let ops_err: Error = OpsError::LocalFileExists {
        path: PathBuf::from("out.txt"),
    }
    .into();
    assert_eq!(AppExitCode::from_error(&ops_err), AppExitCode::Storage);

    let wrapped_missing_token: Error = OpsError::Operator(OperatorError::MissingRefreshToken {
        storage: "mydropbox".to_owned(),
    })
    .into();
    assert_eq!(
        AppExitCode::from_error(&wrapped_missing_token),
        AppExitCode::Auth
    );

    let usage_err = anyhow!("storage 'mys3' is of type 's3'; 'auth' is only supported for Dropbox");
    assert_eq!(AppExitCode::from_error(&usage_err), AppExitCode::Usage);
}
