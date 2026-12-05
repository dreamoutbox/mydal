use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::config::writer;
use crate::config::{ConfigFile, DropboxConfig, S3Config, StorageConfig, StorageName};

fn sample_s3() -> StorageConfig {
    StorageConfig::S3(S3Config {
        bucket: "mydal-dev".to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "rustfsadmin".to_owned(),
        secret_access_key: "rustfsadmin".to_owned(),
        endpoint: Some("http://localhost:9000".to_owned()),
    })
}

fn sample_dropbox() -> StorageConfig {
    StorageConfig::Dropbox(DropboxConfig {
        app_key: "ak".to_owned(),
        app_secret: "as".to_owned(),
        refresh_token: "rt".to_owned(),
    })
}

#[test]
fn creates_valid_toml_for_s3_and_dropbox() {
    let s3_name = StorageName::new("devs3").unwrap();
    let dbx_name = StorageName::new("mydropbox").unwrap();

    let first =
        writer::upsert_storage_in_toml(None, Path::new("mydal.toml"), &s3_name, &sample_s3())
            .unwrap();
    let second = writer::upsert_storage_in_toml(
        Some(&first),
        Path::new("mydal.toml"),
        &dbx_name,
        &sample_dropbox(),
    )
    .unwrap();

    let parsed = ConfigFile::parse_str(&second, Path::new("mydal.toml")).unwrap();
    assert_eq!(parsed.storage.len(), 2);
    assert_eq!(parsed.storage[&s3_name], sample_s3());
    assert_eq!(parsed.storage[&dbx_name], sample_dropbox());
}

#[test]
fn preserves_existing_comments_and_entries_on_insert_and_overwrite() {
    let existing = r#"# Top comment
[storage.existing]
type = "dropbox"
app_key = "k1"
app_secret = "s1"
refresh_token = "r1"
"#;

    let added_name = StorageName::new("devs3").unwrap();
    let after_insert = writer::upsert_storage_in_toml(
        Some(existing),
        Path::new("mydal.toml"),
        &added_name,
        &sample_s3(),
    )
    .unwrap();
    assert!(after_insert.contains("# Top comment"));

    let existing_name = StorageName::new("existing").unwrap();
    let updated = StorageConfig::Dropbox(DropboxConfig {
        app_key: "k2".to_owned(),
        app_secret: "s2".to_owned(),
        refresh_token: "r2".to_owned(),
    });
    let after_overwrite = writer::upsert_storage_in_toml(
        Some(&after_insert),
        Path::new("mydal.toml"),
        &existing_name,
        &updated,
    )
    .unwrap();

    assert!(after_overwrite.contains("# Top comment"));
    let parsed = ConfigFile::parse_str(&after_overwrite, Path::new("mydal.toml")).unwrap();
    assert_eq!(parsed.storage[&existing_name], updated);
    assert_eq!(parsed.storage[&added_name], sample_s3());
}

#[test]
fn writes_file_creates_parents_detects_existence_and_sets_unix_mode() {
    let dir = TempDir::new().unwrap();
    let nested = dir.path().join("sub").join("mydal.dev.toml");
    let name = StorageName::new("devs3").unwrap();

    assert!(!writer::storage_exists_in_file(&nested, &name).unwrap());

    writer::write_storage_entry(&nested, &name, &sample_s3()).unwrap();
    assert!(writer::storage_exists_in_file(&nested, &name).unwrap());

    let loaded = ConfigFile::load(&nested).unwrap();
    assert_eq!(loaded.storage[&name], sample_s3());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = fs::metadata(&nested).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn updates_dropbox_refresh_token_preserving_comments_and_sibling_storages() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("mydal.dev.toml");
    let raw = r#"# Personal and dev configs
[storage.devs3]
type = "s3"
bucket = "mydal-dev"
region = "us-east-1"
access_key_id = "k"
secret_access_key = "s"

# Dropbox account
[storage.mydropbox]
type = "dropbox"
app_key = "ak"
app_secret = "as"
refresh_token = "old-token"
"#;
    fs::write(&path, raw).unwrap();

    let dbx_name = StorageName::new("mydropbox").unwrap();
    writer::update_dropbox_refresh_token(&path, &dbx_name, "new-refresh-token").unwrap();

    let updated_raw = fs::read_to_string(&path).unwrap();
    assert!(updated_raw.contains("# Personal and dev configs"));
    assert!(updated_raw.contains("# Dropbox account"));

    let parsed = ConfigFile::load(&path).unwrap();
    assert_eq!(parsed.storage.len(), 2);
    match &parsed.storage[&dbx_name] {
        StorageConfig::Dropbox(cfg) => {
            assert_eq!(cfg.app_key, "ak");
            assert_eq!(cfg.app_secret, "as");
            assert_eq!(cfg.refresh_token, "new-refresh-token");
        }
        other => panic!("expected Dropbox, got {other:?}"),
    }
}

#[test]
fn deletes_storage_entry_preserving_comments_and_sibling_storages() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("mydal.dev.toml");
    let raw = r#"# Top comment
[storage.devs3]
type = "s3"
bucket = "mydal-dev"
region = "us-east-1"
access_key_id = "k"
secret_access_key = "s"

# Dropbox account
[storage.mydropbox]
type = "dropbox"
app_key = "ak"
app_secret = "as"
refresh_token = "rt"
"#;
    fs::write(&path, raw).unwrap();

    let missing = StorageName::new("nope").unwrap();
    assert!(!writer::delete_storage_entry(&path, &missing).unwrap());

    let dbx_name = StorageName::new("mydropbox").unwrap();
    assert!(writer::delete_storage_entry(&path, &dbx_name).unwrap());

    let updated = fs::read_to_string(&path).unwrap();
    assert!(updated.contains("# Top comment"));
    let parsed = ConfigFile::load(&path).unwrap();
    assert_eq!(parsed.storage.len(), 1);
    assert!(
        parsed
            .storage
            .contains_key(&StorageName::new("devs3").unwrap())
    );

    // Deleting the last remaining storage leaves a valid empty config file.
    let s3_name = StorageName::new("devs3").unwrap();
    assert!(writer::delete_storage_entry(&path, &s3_name).unwrap());
    let parsed_empty = ConfigFile::load(&path).unwrap();
    assert!(parsed_empty.storage.is_empty());

    // Deleting from a non-existent file returns Ok(false).
    assert!(!writer::delete_storage_entry(&dir.path().join("missing.toml"), &s3_name).unwrap());
}
