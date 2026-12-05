use std::fs;

use tempfile::TempDir;

use crate::config::gitignore;

#[test]
fn creates_gitignore_when_missing_and_is_idempotent() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(".gitignore");

    assert!(!gitignore::gitignore_has_secret_pattern(&path).unwrap());
    assert!(gitignore::ensure_secret_pattern_in_gitignore(&path).unwrap());
    assert!(gitignore::gitignore_has_secret_pattern(&path).unwrap());
    assert!(!gitignore::ensure_secret_pattern_in_gitignore(&path).unwrap());

    let content = fs::read_to_string(&path).unwrap();
    assert_eq!(content, "mydal.*.toml\n");
}

#[test]
fn appends_newline_before_pattern_when_existing_file_lacks_trailing_newline() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(".gitignore");
    fs::write(&path, "/target").unwrap();

    assert!(gitignore::ensure_secret_pattern_in_gitignore(&path).unwrap());
    let content = fs::read_to_string(&path).unwrap();
    assert_eq!(content, "/target\nmydal.*.toml\n");
}
