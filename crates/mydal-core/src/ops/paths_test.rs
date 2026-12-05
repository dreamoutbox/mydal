use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::ops::paths;

#[test]
fn normalizes_list_prefixes() {
    assert_eq!(paths::normalize_list_prefix(""), "");
    assert_eq!(paths::normalize_list_prefix("/"), "");
    assert_eq!(paths::normalize_list_prefix("///"), "");
    assert_eq!(paths::normalize_list_prefix("/logs"), "logs/");
    assert_eq!(paths::normalize_list_prefix("logs/2026/"), "logs/2026/");
}

#[test]
fn resolves_upload_remote_paths() {
    let local = Path::new("/tmp/dir/report.txt");
    assert_eq!(
        paths::resolve_upload_remote_path(local, "/uploads/").unwrap(),
        "uploads/report.txt"
    );
    assert_eq!(
        paths::resolve_upload_remote_path(local, "/").unwrap(),
        "report.txt"
    );
    assert_eq!(
        paths::resolve_upload_remote_path(local, "/uploads/custom.txt").unwrap(),
        "uploads/custom.txt"
    );
    assert!(paths::resolve_upload_remote_path(local, "").is_err());
}

#[test]
fn resolves_download_local_paths() {
    let dir = TempDir::new().unwrap();
    let into_existing_dir =
        paths::resolve_download_local_path("/remote/sub/file.bin", dir.path()).unwrap();
    assert_eq!(into_existing_dir, dir.path().join("file.bin"));

    let explicit_file = dir.path().join("renamed.bin");
    let to_file =
        paths::resolve_download_local_path("/remote/sub/file.bin", &explicit_file).unwrap();
    assert_eq!(to_file, explicit_file);

    let trailing_slash = PathBuf::from("/tmp/out/");
    let joined = paths::resolve_download_local_path("file.bin", &trailing_slash).unwrap();
    assert_eq!(joined, PathBuf::from("/tmp/out/file.bin"));

    assert!(paths::resolve_download_local_path("/dir/", dir.path()).is_err());
}
