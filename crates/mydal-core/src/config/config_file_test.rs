use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::config::{ConfigFile, StorageConfig, StorageKind, StorageName};

const TEST_PATH: &str = "mydal.dev.toml";

#[test]
fn parses_multi_storage_file() {
    let raw = r#"
[storage.devs3]
type = "s3"
bucket = "mydal-dev"
region = "us-east-1"
endpoint = "http://localhost:9000"
access_key_id = "rustfsadmin"
secret_access_key = "rustfsadmin"

[storage.aws_prod]
type = "s3"
bucket = "prod-bucket"
region = "ap-southeast-1"
access_key_id = "AKIA"
secret_access_key = "SECRET"

[storage.mydropbox]
type = "dropbox"
app_key = "key123"
app_secret = "sec456"
refresh_token = "tok789"
"#;

    let parsed = ConfigFile::parse_str(raw, Path::new(TEST_PATH)).unwrap();
    assert_eq!(parsed.storage.len(), 3);

    let devs3 = &parsed.storage[&StorageName::new("devs3").unwrap()];
    assert_eq!(devs3.kind(), StorageKind::S3);
    match devs3 {
        StorageConfig::S3(s3) => {
            assert_eq!(s3.bucket, "mydal-dev");
            assert_eq!(s3.endpoint.as_deref(), Some("http://localhost:9000"));
        }
        other => panic!("expected S3, got {other:?}"),
    }

    let aws = &parsed.storage[&StorageName::new("aws_prod").unwrap()];
    match aws {
        StorageConfig::S3(s3) => assert!(s3.endpoint.is_none()),
        other => panic!("expected S3, got {other:?}"),
    }

    let dbx = &parsed.storage[&StorageName::new("mydropbox").unwrap()];
    assert_eq!(dbx.kind(), StorageKind::Dropbox);
    match dbx {
        StorageConfig::Dropbox(cfg) => {
            assert_eq!(cfg.app_key, "key123");
            assert_eq!(cfg.app_secret, "sec456");
            assert_eq!(cfg.refresh_token, "tok789");
        }
        other => panic!("expected Dropbox, got {other:?}"),
    }
}

#[test]
fn rejects_each_missing_required_s3_field() {
    let cases = [
        (
            "bucket",
            r#"
[storage.s]
type = "s3"
region = "us-east-1"
access_key_id = "a"
secret_access_key = "b"
"#,
        ),
        (
            "region",
            r#"
[storage.s]
type = "s3"
bucket = "b"
access_key_id = "a"
secret_access_key = "b"
"#,
        ),
        (
            "access_key_id",
            r#"
[storage.s]
type = "s3"
bucket = "b"
region = "us-east-1"
secret_access_key = "b"
"#,
        ),
        (
            "secret_access_key",
            r#"
[storage.s]
type = "s3"
bucket = "b"
region = "us-east-1"
access_key_id = "a"
"#,
        ),
    ];

    for (missing_key, toml_src) in cases {
        let err = ConfigFile::parse_str(toml_src, Path::new(TEST_PATH)).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains(TEST_PATH), "expected path in error: {msg}");
        assert!(
            msg.contains(missing_key),
            "expected missing key '{missing_key}' in error: {msg}"
        );
    }
}

#[test]
fn rejects_each_missing_required_dropbox_field() {
    let cases = [
        (
            "app_key",
            r#"
[storage.d]
type = "dropbox"
app_secret = "s"
refresh_token = "r"
"#,
        ),
        (
            "app_secret",
            r#"
[storage.d]
type = "dropbox"
app_key = "k"
refresh_token = "r"
"#,
        ),
        (
            "refresh_token",
            r#"
[storage.d]
type = "dropbox"
app_key = "k"
app_secret = "s"
"#,
        ),
    ];

    for (missing_key, toml_src) in cases {
        let err = ConfigFile::parse_str(toml_src, Path::new(TEST_PATH)).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains(TEST_PATH), "expected path in error: {msg}");
        assert!(
            msg.contains(missing_key),
            "expected missing key '{missing_key}' in error: {msg}"
        );
    }
}

#[test]
fn rejects_unknown_storage_type() {
    let raw = r#"
[storage.other]
type = "gcs"
bucket = "b"
"#;
    let err = ConfigFile::parse_str(raw, Path::new(TEST_PATH)).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains(TEST_PATH), "expected path in error: {msg}");
    assert!(msg.contains("gcs"), "expected bad type in error: {msg}");
}

#[test]
fn rejects_unknown_field_in_storage_and_top_level() {
    let bad_s3_field = r#"
[storage.s]
type = "s3"
bucket = "b"
region = "us-east-1"
access_key_id = "a"
secret_access_key = "b"
endpint = "http://typo"
"#;
    let err = ConfigFile::parse_str(bad_s3_field, Path::new(TEST_PATH)).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains(TEST_PATH), "expected path in error: {msg}");
    assert!(msg.contains("endpint"), "expected typo key in error: {msg}");

    let bad_top = r#"
extra_key = 1
"#;
    let err = ConfigFile::parse_str(bad_top, Path::new(TEST_PATH)).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("extra_key"), "expected key in error: {msg}");
}

#[test]
fn rejects_invalid_and_reserved_storage_names_in_toml() {
    for name in ["BadName", "init", "help"] {
        let raw = format!(
            r#"
[storage.{name}]
type = "dropbox"
app_key = "k"
app_secret = "s"
refresh_token = "r"
"#
        );
        let err = ConfigFile::parse_str(&raw, Path::new(TEST_PATH)).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains(TEST_PATH), "expected path in error: {msg}");
    }
}

#[test]
fn loads_from_disk_and_reports_missing_file() {
    let dir = TempDir::new().unwrap();
    let file_path = dir.path().join("mydal.toml");
    fs::write(
        &file_path,
        r#"
[storage.d]
type = "dropbox"
app_key = "k"
app_secret = "s"
refresh_token = "r"
"#,
    )
    .unwrap();

    let loaded = ConfigFile::load(&file_path).unwrap();
    assert!(loaded.storage.contains_key(&StorageName::new("d").unwrap()));

    let missing = dir.path().join("missing.toml");
    let err = ConfigFile::load(&missing).unwrap_err();
    assert!(err.to_string().contains("missing.toml"));
}

#[test]
fn debug_output_redacts_secrets() {
    let raw = r#"
[storage.s]
type = "s3"
bucket = "b"
region = "us-east-1"
access_key_id = "AKIA"
secret_access_key = "super-secret-s3"

[storage.d]
type = "dropbox"
app_key = "key"
app_secret = "super-secret-dbx"
refresh_token = "super-secret-token"
"#;
    let parsed = ConfigFile::parse_str(raw, Path::new(TEST_PATH)).unwrap();
    let rendered = format!("{parsed:?}");
    assert!(!rendered.contains("super-secret-s3"));
    assert!(!rendered.contains("super-secret-dbx"));
    assert!(!rendered.contains("super-secret-token"));
    assert!(rendered.contains("[REDACTED]"));
}
