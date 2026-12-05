use std::fs;

use tempfile::TempDir;

use crate::config::{DropboxConfig, S3Config, StorageConfig, StorageKind, StorageName};
use crate::manager::{ManagerError, StorageManager, StorageManagerOptions, StorageUpdate};

fn sample_s3(bucket: &str, secret: &str) -> StorageConfig {
    StorageConfig::S3(S3Config {
        bucket: bucket.to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "key-id".to_owned(),
        secret_access_key: secret.to_owned(),
        endpoint: Some("http://localhost:9000".to_owned()),
    })
}

fn sample_dropbox(refresh_token: &str) -> StorageConfig {
    StorageConfig::Dropbox(DropboxConfig {
        app_key: "app-key".to_owned(),
        app_secret: "app-secret".to_owned(),
        refresh_token: refresh_token.to_owned(),
    })
}

#[test]
fn manages_multiple_storages_across_files_and_reloads_external_edits() {
    let dir = TempDir::new().unwrap();
    let manager = StorageManager::from_dir(dir.path()).unwrap();
    assert!(manager.list_storages().unwrap().is_empty());
    assert!(manager.is_config_dir_writable());

    let devs3 = StorageName::new("devs3").unwrap();
    let mydropbox = StorageName::new("mydropbox").unwrap();

    let dev_path = manager
        .upsert_storage("mydal.dev.toml", &devs3, &sample_s3("dev-b", "s3-secret"))
        .unwrap();
    assert_eq!(dev_path, dir.path().join("mydal.dev.toml"));

    let dbx_path = manager
        .upsert_storage("mydal.toml", &mydropbox, &sample_dropbox("old-rt"))
        .unwrap();
    assert_eq!(dbx_path, dir.path().join("mydal.toml"));

    let summaries = manager.list_storages().unwrap();
    assert_eq!(summaries.len(), 2);
    assert_eq!(summaries[0].name, devs3);
    assert_eq!(summaries[0].kind, StorageKind::S3);
    assert_eq!(summaries[1].name, mydropbox);
    assert_eq!(summaries[1].kind, StorageKind::Dropbox);

    // Duplicate storage in another file is rejected without corrupting config_dir.
    let dup = manager.upsert_storage("mydal.prod.toml", &devs3, &sample_s3("other", "x"));
    assert!(matches!(dup, Err(ManagerError::DuplicateStorage { .. })));

    // Updating non-secret fields preserves existing secrets when omitted.
    manager
        .update_storage(
            &devs3,
            &StorageUpdate::S3 {
                bucket: "dev-b-v2".to_owned(),
                region: "eu-west-1".to_owned(),
                endpoint: None,
                access_key_id: "key-id-2".to_owned(),
                secret_access_key: None,
            },
        )
        .unwrap();
    let updated_s3 = manager.get_storage(&devs3).unwrap();
    match updated_s3.config {
        StorageConfig::S3(cfg) => {
            assert_eq!(cfg.bucket, "dev-b-v2");
            assert_eq!(cfg.region, "eu-west-1");
            assert_eq!(cfg.endpoint, None);
            assert_eq!(cfg.access_key_id, "key-id-2");
            assert_eq!(cfg.secret_access_key, "s3-secret");
        }
        other => panic!("expected S3, got {other:?}"),
    }

    // Dropbox refresh token update works on Dropbox and rejects S3.
    assert!(matches!(
        manager.update_dropbox_refresh_token(&devs3, "tok"),
        Err(ManagerError::NotDropbox { .. })
    ));
    manager
        .update_dropbox_refresh_token(&mydropbox, "new-rt")
        .unwrap();
    match manager.get_storage(&mydropbox).unwrap().config {
        StorageConfig::Dropbox(cfg) => assert_eq!(cfg.refresh_token, "new-rt"),
        other => panic!("expected Dropbox, got {other:?}"),
    }

    // External file edit is picked up by reload().
    fs::write(
        dir.path().join("mydal.ext.toml"),
        r#"
[storage.ext]
type = "s3"
bucket = "ext-b"
region = "us-west-2"
access_key_id = "k"
secret_access_key = "s"
"#,
    )
    .unwrap();
    assert_eq!(manager.reload().unwrap(), 3);
    assert!(
        manager
            .get_storage(&StorageName::new("ext").unwrap())
            .is_ok()
    );

    // Deleting removes storage from disk and in-memory registry.
    manager.delete_storage(&mydropbox).unwrap();
    assert!(matches!(
        manager.get_storage(&mydropbox),
        Err(ManagerError::UnknownStorage { .. })
    ));
    assert_eq!(manager.list_storages().unwrap().len(), 2);
}

#[test]
fn rejects_path_traversal_file_names() {
    let dir = TempDir::new().unwrap();
    let manager = StorageManager::from_dir(dir.path()).unwrap();
    let name = StorageName::new("devs3").unwrap();

    assert!(
        manager
            .upsert_storage("../mydal.toml", &name, &sample_s3("b", "s"))
            .is_err()
    );
    assert!(
        manager
            .upsert_storage("sub/mydal.toml", &name, &sample_s3("b", "s"))
            .is_err()
    );
    assert!(
        manager
            .upsert_storage("mydal.example.toml", &name, &sample_s3("b", "s"))
            .is_err()
    );
}

#[test]
fn protects_global_only_entries_from_mutation() {
    let global_dir = TempDir::new().unwrap();
    let managed_dir = TempDir::new().unwrap();

    fs::write(
        global_dir.path().join("mydal.toml"),
        r#"
[storage.globalonly]
type = "s3"
bucket = "gb"
region = "us-east-1"
access_key_id = "k"
secret_access_key = "s"
"#,
    )
    .unwrap();

    let manager = StorageManager::load(StorageManagerOptions {
        config_dir: managed_dir.path().to_path_buf(),
        include_global: true,
        global_dir: Some(global_dir.path().to_path_buf()),
    })
    .unwrap();

    let name = StorageName::new("globalonly").unwrap();
    assert!(manager.get_storage(&name).is_ok());
    assert!(matches!(
        manager.delete_storage(&name),
        Err(ManagerError::ConfigOutsideManagedDir { .. })
    ));
}

#[cfg(unix)]
#[test]
fn detects_and_reports_read_only_config_directory() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let manager = StorageManager::from_dir(dir.path()).unwrap();
    let original_perms = fs::metadata(dir.path()).unwrap().permissions();

    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();

    let is_writable = manager.is_config_dir_writable();
    let write_res = manager.upsert_storage(
        "mydal.toml",
        &StorageName::new("devs3").unwrap(),
        &sample_s3("b", "s"),
    );

    // Restore permissions before assertions so TempDir cleanup always succeeds.
    fs::set_permissions(dir.path(), original_perms).unwrap();

    // Note: if tests ever run as root (UID 0), Unix ignores 0o555 on local FS.
    if !is_writable {
        assert!(matches!(
            write_res,
            Err(ManagerError::ReadOnlyConfigDir { .. })
        ));
    }
}
