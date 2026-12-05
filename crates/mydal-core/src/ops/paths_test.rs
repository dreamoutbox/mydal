use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::ops::DeleteTarget;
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
fn joins_remote_dir_and_relative_local_paths() {
    let nested = Path::new("sub").join("deep").join("file.txt");
    assert_eq!(
        paths::join_remote_dir_path("/mydir", &nested).unwrap(),
        "mydir/sub/deep/file.txt"
    );
    assert_eq!(
        paths::join_remote_dir_path("/mydir/", &nested).unwrap(),
        "mydir/sub/deep/file.txt"
    );
    assert_eq!(
        paths::join_remote_dir_path("/", &nested).unwrap(),
        "sub/deep/file.txt"
    );
    assert!(paths::join_remote_dir_path("", &nested).is_err());
    assert!(paths::join_remote_dir_path("/mydir", Path::new("")).is_err());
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

#[test]
fn normalizes_delete_targets_and_rejects_root() {
    assert_eq!(
        paths::normalize_delete_target("/sub1/").unwrap(),
        DeleteTarget::Directory("sub1/".to_owned())
    );
    assert_eq!(
        paths::normalize_delete_target("/sub1/nested/").unwrap(),
        DeleteTarget::Directory("sub1/nested/".to_owned())
    );
    assert_eq!(
        paths::normalize_delete_target("/sub1/file.txt").unwrap(),
        DeleteTarget::Path("sub1/file.txt".to_owned())
    );
    assert_eq!(
        paths::normalize_delete_target("/sub1").unwrap(),
        DeleteTarget::Path("sub1".to_owned())
    );
    assert!(paths::normalize_delete_target("").is_err());
    assert!(paths::normalize_delete_target("/").is_err());
    assert!(paths::normalize_delete_target("///").is_err());
}

#[test]
fn resolves_download_dir_entry_paths_and_blocks_traversal() {
    let base = Path::new("/tmp/dl");
    assert_eq!(
        paths::resolve_download_dir_entry_path("mydir/", "mydir/a.txt", base).unwrap(),
        base.join("a.txt")
    );
    assert_eq!(
        paths::resolve_download_dir_entry_path("mydir/", "mydir/sub/b.txt", base).unwrap(),
        base.join("sub").join("b.txt")
    );
    assert_eq!(
        paths::resolve_download_dir_entry_path("", "sub/b.txt", base).unwrap(),
        base.join("sub").join("b.txt")
    );

    assert!(paths::resolve_download_dir_entry_path("mydir/", "mydir/../escape.txt", base).is_err());
    assert!(paths::resolve_download_dir_entry_path("mydir/", "other/a.txt", base).is_err());
    assert!(paths::resolve_download_dir_entry_path("mydir/", "mydir/sub/", base).is_err());
}

#[test]
fn joins_listed_child_names_with_parent_prefix() {
    assert_eq!(
        paths::join_listed_child("mydir/", "myfile2.txt"),
        "mydir/myfile2.txt"
    );
    assert_eq!(paths::join_listed_child("mydir/", "sub1/"), "mydir/sub1/");
    assert_eq!(
        paths::join_listed_child("mydir/sub1/", "deep.txt"),
        "mydir/sub1/deep.txt"
    );
    assert_eq!(paths::join_listed_child("", "root.txt"), "root.txt");
    assert_eq!(paths::join_listed_child("mydir/", "mydir/"), "mydir/mydir/");
}

#[test]
fn normalizes_directory_paths_and_rejects_root_or_traversal() {
    assert_eq!(paths::normalize_directory_path("/docs").unwrap(), "docs/");
    assert_eq!(
        paths::normalize_directory_path("/docs/2026/").unwrap(),
        "docs/2026/"
    );
    assert_eq!(
        paths::normalize_directory_path("nested/sub").unwrap(),
        "nested/sub/"
    );

    assert!(paths::normalize_directory_path("").is_err());
    assert!(paths::normalize_directory_path("/").is_err());
    assert!(paths::normalize_directory_path("///").is_err());
    assert!(paths::normalize_directory_path("docs/../secret").is_err());
    assert!(paths::normalize_directory_path(r"docs\sub").is_err());
}
