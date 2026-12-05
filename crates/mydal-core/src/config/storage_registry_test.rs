use std::fs;

use tempfile::TempDir;

use crate::config::discovery;
use crate::config::{ConfigError, StorageConfig, StorageRegistry};

fn s3_block(name: &str, bucket: &str) -> String {
    format!(
        r#"
[storage.{name}]
type = "s3"
bucket = "{bucket}"
region = "us-east-1"
access_key_id = "key"
secret_access_key = "secret"
"#
    )
}

#[test]
fn recognizes_valid_config_file_names() {
    assert!(discovery::is_config_file_name("mydal.toml"));
    assert!(discovery::is_config_file_name("mydal.dev.toml"));
    assert!(discovery::is_config_file_name("mydal.prod.toml"));
    assert!(!discovery::is_config_file_name("mydal.example.toml"));
    assert!(!discovery::is_config_file_name("mydal..toml"));
    assert!(!discovery::is_config_file_name("other.toml"));
    assert!(!discovery::is_config_file_name("mydal.toml.bak"));

    assert!(!discovery::is_secret_config_file("mydal.toml"));
    assert!(discovery::is_secret_config_file("mydal.dev.toml"));
    assert!(!discovery::is_secret_config_file("mydal.example.toml"));

    assert!(discovery::validate_config_file_name("mydal.toml").is_ok());
    assert!(discovery::validate_config_file_name("mydal.dev.toml").is_ok());
    assert!(discovery::validate_config_file_name("mydal.example.toml").is_err());
    assert!(discovery::validate_config_file_name("sub/mydal.toml").is_err());
    assert!(discovery::validate_config_file_name("../mydal.toml").is_err());
}

#[test]
fn suggests_default_plus_existing_config_files_in_dir() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("mydal.dev.toml"), "").unwrap();
    fs::write(dir.path().join("mydal.prod.toml"), "").unwrap();
    fs::write(dir.path().join("mydal.example.toml"), "").unwrap();

    let suggested = discovery::suggested_file_names(dir.path());
    assert_eq!(
        suggested,
        vec![
            "mydal.toml".to_owned(),
            "mydal.dev.toml".to_owned(),
            "mydal.prod.toml".to_owned(),
        ]
    );
}

#[test]
fn loads_single_directory_in_isolation() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("mydal.toml");
    fs::write(&file, s3_block("isolated", "iso-bucket")).unwrap();

    let reg = StorageRegistry::load_from_dir(dir.path()).unwrap();
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.get("isolated").unwrap().source_path, file);
}

#[test]
fn loads_global_only() {
    let global = TempDir::new().unwrap();
    let project = TempDir::new().unwrap();
    let global_file = global.path().join("mydal.toml");
    fs::write(&global_file, s3_block("shared", "global-bucket")).unwrap();

    let reg = StorageRegistry::load_from_dirs(Some(global.path()), project.path()).unwrap();
    assert_eq!(reg.len(), 1);
    assert!(!reg.is_empty());

    let entry = reg.get("shared").unwrap();
    assert_eq!(entry.source_path, global_file);
}

#[test]
fn loads_project_only_with_missing_global_dir() {
    let project = TempDir::new().unwrap();
    let missing_global = project.path().join("does-not-exist");
    let proj_file = project.path().join("mydal.toml");
    fs::write(&proj_file, s3_block("local", "local-bucket")).unwrap();

    let reg = StorageRegistry::load_from_dirs(Some(&missing_global), project.path()).unwrap();
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.get("local").unwrap().source_path, proj_file);
}

#[test]
fn project_overrides_global_while_preserving_other_global_entries() {
    let global = TempDir::new().unwrap();
    let project = TempDir::new().unwrap();

    let global_file = global.path().join("mydal.toml");
    fs::write(
        &global_file,
        format!(
            "{}\n{}",
            s3_block("shared", "global-bucket"),
            s3_block("global_only", "g-only-bucket")
        ),
    )
    .unwrap();

    let project_file = project.path().join("mydal.dev.toml");
    fs::write(&project_file, s3_block("shared", "project-bucket")).unwrap();

    let reg = StorageRegistry::load_from_dirs(Some(global.path()), project.path()).unwrap();
    assert_eq!(reg.len(), 2);

    let shared = reg.get("shared").unwrap();
    assert_eq!(shared.source_path, project_file);
    match &shared.config {
        StorageConfig::S3(s3) => assert_eq!(s3.bucket, "project-bucket"),
        other => panic!("expected S3, got {other:?}"),
    }

    let global_only = reg.get("global_only").unwrap();
    assert_eq!(global_only.source_path, global_file);
}

#[test]
fn loads_multiple_labelled_files_and_skips_example_and_unrelated() {
    let project = TempDir::new().unwrap();
    let dev_file = project.path().join("mydal.dev.toml");
    let prod_file = project.path().join("mydal.prod.toml");
    let example_file = project.path().join("mydal.example.toml");
    let unrelated_file = project.path().join("Cargo.toml");

    fs::write(&dev_file, s3_block("devs3", "dev-b")).unwrap();
    fs::write(&prod_file, s3_block("prods3", "prod-b")).unwrap();
    // Invalid TOML in example file proves it is never read.
    fs::write(&example_file, "not valid toml = [[[").unwrap();
    fs::write(&unrelated_file, "[package]\nname = \"x\"").unwrap();

    let reg = StorageRegistry::load_from_dirs(None, project.path()).unwrap();
    assert_eq!(reg.len(), 2);
    assert_eq!(reg.get("devs3").unwrap().source_path, dev_file);
    assert_eq!(reg.get("prods3").unwrap().source_path, prod_file);
}

#[test]
fn errors_on_duplicate_storage_within_same_directory() {
    let project = TempDir::new().unwrap();
    let file_a = project.path().join("mydal.dev.toml");
    let file_b = project.path().join("mydal.toml");
    fs::write(&file_a, s3_block("dup", "b1")).unwrap();
    fs::write(&file_b, s3_block("dup", "b2")).unwrap();

    let err = StorageRegistry::load_from_dirs(None, project.path()).unwrap_err();
    match &err {
        ConfigError::DuplicateStorage {
            name,
            first_path,
            second_path,
        } => {
            assert_eq!(name, "dup");
            assert_eq!(first_path, &file_a);
            assert_eq!(second_path, &file_b);
        }
        other => panic!("expected DuplicateStorage, got {other:?}"),
    }
    let msg = err.to_string();
    assert!(msg.contains("mydal.dev.toml"));
    assert!(msg.contains("mydal.toml"));
}
