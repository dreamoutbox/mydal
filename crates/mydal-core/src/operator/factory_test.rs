use crate::config::{DropboxConfig, S3Config, StorageConfig, StorageName};
use crate::operator::{OperatorError, build_operator};

fn valid_s3() -> S3Config {
    S3Config {
        bucket: "mydal-dev".to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "rustfsadmin".to_owned(),
        secret_access_key: "rustfsadmin".to_owned(),
        endpoint: Some("http://localhost:9000".to_owned()),
    }
}

fn valid_dropbox() -> DropboxConfig {
    DropboxConfig {
        app_key: "app-key".to_owned(),
        app_secret: "app-secret".to_owned(),
        refresh_token: "refresh-token".to_owned(),
    }
}

#[test]
fn builds_s3_operator_with_and_without_endpoint() {
    let name = StorageName::new("devs3").unwrap();
    let op = build_operator(&name, &StorageConfig::S3(valid_s3())).unwrap();
    assert_eq!(op.info().name(), "mydal-dev");

    let mut aws = valid_s3();
    aws.endpoint = None;
    let aws_op = build_operator(&name, &StorageConfig::S3(aws)).unwrap();
    assert_eq!(aws_op.info().name(), "mydal-dev");
}

#[test]
fn builds_dropbox_operator_with_refresh_token() {
    let name = StorageName::new("mydropbox").unwrap();
    let op = build_operator(&name, &StorageConfig::Dropbox(valid_dropbox())).unwrap();
    assert_eq!(op.info().scheme(), "dropbox");
}

#[test]
fn rejects_empty_s3_required_fields() {
    let name = StorageName::new("devs3").unwrap();

    let mut cfg = valid_s3();
    cfg.bucket = "   ".to_owned();
    let err = build_operator(&name, &StorageConfig::S3(cfg)).unwrap_err();
    assert!(matches!(
        err,
        OperatorError::EmptyField {
            field: "bucket",
            ..
        }
    ));
    assert!(err.to_string().contains("devs3"));

    let mut cfg = valid_s3();
    cfg.secret_access_key = String::new();
    let err = build_operator(&name, &StorageConfig::S3(cfg)).unwrap_err();
    assert!(matches!(
        err,
        OperatorError::EmptyField {
            field: "secret_access_key",
            ..
        }
    ));
}

#[test]
fn rejects_missing_dropbox_refresh_token_with_auth_hint() {
    let name = StorageName::new("mydropbox").unwrap();
    let mut cfg = valid_dropbox();
    cfg.refresh_token = String::new();

    let err = build_operator(&name, &StorageConfig::Dropbox(cfg)).unwrap_err();
    assert!(matches!(err, OperatorError::MissingRefreshToken { .. }));
    assert!(err.to_string().contains("mydal mydropbox auth"));
}

#[test]
fn rejects_empty_dropbox_app_credentials() {
    let name = StorageName::new("mydropbox").unwrap();
    let mut cfg = valid_dropbox();
    cfg.app_key = String::new();

    let err = build_operator(&name, &StorageConfig::Dropbox(cfg)).unwrap_err();
    assert!(matches!(
        err,
        OperatorError::EmptyField {
            field: "app_key",
            ..
        }
    ));
}
