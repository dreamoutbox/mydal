use std::fs;

use mydal_core::config::{ConfigFile, S3Config, StorageConfig, StorageName};
use tempfile::TempDir;

use crate::init::{InitAnswers, SaveLocation, apply_init_answers};

fn sample_s3() -> StorageConfig {
    StorageConfig::S3(S3Config {
        bucket: "mydal-dev".to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "rustfsadmin".to_owned(),
        secret_access_key: "rustfsadmin".to_owned(),
        endpoint: Some("http://localhost:9000".to_owned()),
    })
}

#[test]
fn applies_init_answers_and_updates_gitignore_for_project_secret_file() {
    let dir = TempDir::new().unwrap();
    let target_path = dir.path().join("mydal.dev.toml");

    let answers = InitAnswers {
        name: StorageName::new("devs3").unwrap(),
        config: sample_s3(),
        location: SaveLocation::Project,
        target_path: target_path.clone(),
        update_gitignore: true,
        project_dir: dir.path().to_path_buf(),
    };

    let updated = apply_init_answers(&answers).unwrap();
    assert!(updated);

    let parsed = ConfigFile::load(&target_path).unwrap();
    assert_eq!(parsed.storage[&answers.name], sample_s3());

    let gitignore = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(gitignore.contains("mydal.*.toml"));

    // Second application does not duplicate the .gitignore entry.
    let updated_again = apply_init_answers(&answers).unwrap();
    assert!(!updated_again);
}
