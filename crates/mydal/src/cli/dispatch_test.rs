use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use clap::Parser;
use mydal_core::config::StorageRegistry;
use tempfile::TempDir;

use crate::cli::{Cli, StorageAction, TopLevelCommand, resolve_dispatch};

fn sample_registry() -> (TempDir, StorageRegistry) {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("mydal.toml"),
        r#"
[storage.mys3]
type = "s3"
bucket = "b"
region = "us-east-1"
access_key_id = "k"
secret_access_key = "s"

[storage.mydropbox]
type = "dropbox"
app_key = "ak"
app_secret = "as"
refresh_token = "rt"
"#,
    )
    .unwrap();
    let reg = StorageRegistry::load_from_dirs(None, dir.path()).unwrap();
    (dir, reg)
}

fn os_args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn parses_init_and_global_config_dir() {
    let parsed = Cli::try_parse_from(["mydal", "--config-dir", "/tmp/cfg", "init"]).unwrap();
    assert_eq!(parsed.config_dir, Some(PathBuf::from("/tmp/cfg")));
    assert!(matches!(parsed.command, TopLevelCommand::Init));
}

#[test]
fn parses_all_storage_actions() {
    let (_dir, reg) = sample_registry();

    let list_default = resolve_dispatch(&os_args(&["mys3", "list"]), &reg).unwrap();
    assert_eq!(
        list_default.action,
        StorageAction::List {
            path: "/".to_owned(),
            recursive: false,
        }
    );

    let list_rec = resolve_dispatch(&os_args(&["mys3", "list", "/dir", "-r"]), &reg).unwrap();
    assert_eq!(
        list_rec.action,
        StorageAction::List {
            path: "/dir".to_owned(),
            recursive: true,
        }
    );

    let upload = resolve_dispatch(
        &os_args(&["mys3", "upload", "./a.txt", "/remote/a.txt"]),
        &reg,
    )
    .unwrap();
    assert_eq!(
        upload.action,
        StorageAction::Upload {
            local: PathBuf::from("./a.txt"),
            remote: "/remote/a.txt".to_owned(),
        }
    );

    let download = resolve_dispatch(
        &os_args(&["mydropbox", "download", "/remote/a.txt", "./local", "-f"]),
        &reg,
    )
    .unwrap();
    assert_eq!(
        download.action,
        StorageAction::Download {
            remote: "/remote/a.txt".to_owned(),
            local: PathBuf::from("./local"),
            force: true,
        }
    );

    let delete =
        resolve_dispatch(&os_args(&["mydropbox", "delete", "/remote/a.txt"]), &reg).unwrap();
    assert_eq!(
        delete.action,
        StorageAction::Delete {
            remote: "/remote/a.txt".to_owned(),
            force: false,
        }
    );

    let check_s3 = resolve_dispatch(&os_args(&["mys3", "check"]), &reg).unwrap();
    assert_eq!(check_s3.action, StorageAction::Check);

    let check_dbx = resolve_dispatch(&os_args(&["mydropbox", "check"]), &reg).unwrap();
    assert_eq!(check_dbx.action, StorageAction::Check);

    let auth = resolve_dispatch(&os_args(&["mydropbox", "auth"]), &reg).unwrap();
    assert_eq!(auth.action, StorageAction::Auth);
}

#[test]
fn rejects_unknown_storage_and_lists_available_ones() {
    let (_dir, reg) = sample_registry();
    let err = resolve_dispatch(&os_args(&["nosuch", "upload", "a", "b"]), &reg).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("unknown storage 'nosuch'"), "got: {msg}");
    assert!(msg.contains("mys3"), "got: {msg}");
    assert!(msg.contains("mydropbox"), "got: {msg}");
    assert!(msg.contains("mydal.toml"), "got: {msg}");
}

#[test]
fn rejects_auth_on_s3_storage() {
    let (_dir, reg) = sample_registry();
    let err = resolve_dispatch(&os_args(&["mys3", "auth"]), &reg).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("only supported for Dropbox"), "got: {msg}");
}

#[test]
fn reserved_init_is_captured_as_builtin_not_external() {
    let parsed = Cli::try_parse_from(["mydal", "init"]).unwrap();
    assert!(matches!(parsed.command, TopLevelCommand::Init));
}
