use std::path::PathBuf;

use crate::config::{
    ConfigError, DropboxConfig, RedactedStorageDetails, RedactedStorageSummary, ResolvedStorage,
    S3Config, StorageConfig, StorageKind, StorageName,
};

#[test]
fn validates_s3_and_dropbox_configs() {
    let valid_s3 = StorageConfig::S3(S3Config {
        bucket: "b".to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "ak".to_owned(),
        secret_access_key: "sk".to_owned(),
        endpoint: None,
    });
    assert!(valid_s3.validate().is_ok());

    let missing_secret = StorageConfig::S3(S3Config {
        bucket: "b".to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "ak".to_owned(),
        secret_access_key: "   ".to_owned(),
        endpoint: None,
    });
    assert!(matches!(
        missing_secret.validate(),
        Err(ConfigError::InvalidField {
            field: "secret_access_key",
            ..
        })
    ));

    let valid_dropbox_without_refresh = StorageConfig::Dropbox(DropboxConfig {
        app_key: "ak".to_owned(),
        app_secret: "as".to_owned(),
        refresh_token: String::new(),
    });
    assert!(valid_dropbox_without_refresh.validate().is_ok());

    let missing_app_key = StorageConfig::Dropbox(DropboxConfig {
        app_key: String::new(),
        app_secret: "as".to_owned(),
        refresh_token: "rt".to_owned(),
    });
    assert!(matches!(
        missing_app_key.validate(),
        Err(ConfigError::InvalidField {
            field: "app_key",
            ..
        })
    ));
}

#[test]
fn redacts_s3_and_dropbox_secrets_in_summary_and_json() {
    let s3_name = StorageName::new("devs3").unwrap();
    let s3_resolved = ResolvedStorage {
        config: StorageConfig::S3(S3Config {
            bucket: "mydal-dev".to_owned(),
            region: "us-east-1".to_owned(),
            access_key_id: "AKIA_PUBLIC".to_owned(),
            secret_access_key: "SUPER_SECRET_S3_KEY".to_owned(),
            endpoint: Some("http://localhost:9000".to_owned()),
        }),
        source_path: PathBuf::from("/config/mydal.dev.toml"),
    };

    let s3_summary = RedactedStorageSummary::from_resolved(&s3_name, &s3_resolved);
    assert_eq!(s3_summary.kind, StorageKind::S3);
    assert_eq!(s3_summary.source_file_name(), Some("mydal.dev.toml"));
    assert_eq!(
        s3_summary.details,
        RedactedStorageDetails::S3 {
            bucket: "mydal-dev".to_owned(),
            region: "us-east-1".to_owned(),
            endpoint: Some("http://localhost:9000".to_owned()),
            access_key_id: "AKIA_PUBLIC".to_owned(),
            has_secret_access_key: true,
        }
    );
    let s3_json = serde_json::to_string(&s3_summary).unwrap();
    assert!(!s3_json.contains("SUPER_SECRET_S3_KEY"));

    let dbx_name = StorageName::new("mydropbox").unwrap();
    let dbx_resolved = ResolvedStorage {
        config: StorageConfig::Dropbox(DropboxConfig {
            app_key: "DROPBOX_APP_KEY".to_owned(),
            app_secret: "SUPER_SECRET_DBX_APP".to_owned(),
            refresh_token: "SUPER_SECRET_REFRESH_TOKEN".to_owned(),
        }),
        source_path: PathBuf::from("/config/mydal.toml"),
    };

    let dbx_summary = RedactedStorageSummary::from_resolved(&dbx_name, &dbx_resolved);
    assert_eq!(dbx_summary.kind, StorageKind::Dropbox);
    assert_eq!(
        dbx_summary.details,
        RedactedStorageDetails::Dropbox {
            app_key: "DROPBOX_APP_KEY".to_owned(),
            has_app_secret: true,
            has_refresh_token: true,
        }
    );
    let dbx_json = serde_json::to_string(&dbx_summary).unwrap();
    assert!(!dbx_json.contains("SUPER_SECRET_DBX_APP"));
    assert!(!dbx_json.contains("SUPER_SECRET_REFRESH_TOKEN"));
}
