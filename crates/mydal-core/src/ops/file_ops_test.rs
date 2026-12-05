use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::ops::file_ops::collect_directory_files;

#[tokio::test]
async fn collects_nested_directory_files_in_sorted_order() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("b.txt"), b"b").unwrap();
    fs::create_dir_all(dir.path().join("nested").join("deep")).unwrap();
    fs::write(dir.path().join("nested").join("a.txt"), b"a").unwrap();
    fs::write(dir.path().join("nested").join("deep").join("c.txt"), b"c").unwrap();
    // Empty subdirectory produces no file entries.
    fs::create_dir(dir.path().join("empty_sub")).unwrap();

    let collected = collect_directory_files(dir.path()).await.unwrap();
    let rels: Vec<PathBuf> = collected.into_iter().map(|(_, rel)| rel).collect();
    assert_eq!(
        rels,
        vec![
            PathBuf::from("b.txt"),
            PathBuf::from("nested").join("a.txt"),
            PathBuf::from("nested").join("deep").join("c.txt"),
        ]
    );
}

#[tokio::test]
async fn collects_empty_directory_without_error() {
    let dir = TempDir::new().unwrap();
    let collected = collect_directory_files(dir.path()).await.unwrap();
    assert!(collected.is_empty());
}
