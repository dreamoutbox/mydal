#![cfg(feature = "rustfs-tests")]

use std::env;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tempfile::TempDir;

fn mydal_bin() -> &'static str {
    env!("CARGO_BIN_EXE_mydal")
}

fn s3_endpoint() -> String {
    env::var("MYDAL_TEST_S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:9000".to_owned())
}

fn unique_prefix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("itest-{}-{nanos}", std::process::id())
}

#[test]
fn s3_crud_round_trip_against_rustfs() {
    let workspace = TempDir::new().unwrap();
    let endpoint = s3_endpoint();

    fs::write(
        workspace.path().join("mydal.dev.toml"),
        format!(
            r#"
[storage.devs3]
type = "s3"
bucket = "mydal-dev"
region = "us-east-1"
endpoint = "{endpoint}"
access_key_id = "rustfsadmin"
secret_access_key = "rustfsadmin"
"#
        ),
    )
    .unwrap();

    // Generate a 600 KiB deterministic payload to exercise multi-chunk streaming.
    let payload: Vec<u8> = (0..(600 * 1024)).map(|i| (i % 251) as u8).collect();
    let src_file = workspace.path().join("sample.bin");
    fs::write(&src_file, &payload).unwrap();

    let prefix = unique_prefix();
    let remote_dir = format!("/{prefix}/nested/");
    let remote_file = format!("{prefix}/nested/sample.bin");

    // 0. Connectivity check succeeds against RustFS.
    let check = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "check"])
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "check failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );

    // 1. Upload to remote directory (appends local file name).
    let upload = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "upload"])
        .arg(&src_file)
        .arg(&remote_dir)
        .output()
        .unwrap();
    assert!(
        upload.status.success(),
        "upload failed: {}",
        String::from_utf8_lossy(&upload.stderr)
    );

    // 2. Recursive list under prefix includes the uploaded object.
    let list = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "list", &format!("/{prefix}"), "--recursive"])
        .output()
        .unwrap();
    assert!(
        list.status.success(),
        "list failed: {}",
        String::from_utf8_lossy(&list.stderr)
    );
    let list_stdout = String::from_utf8_lossy(&list.stdout);
    assert!(
        list_stdout.lines().any(|line| line == remote_file),
        "expected '{remote_file}' in list output:\n{list_stdout}"
    );

    // 3. Download into an existing local directory and verify exact bytes.
    let out_dir = workspace.path().join("downloads");
    fs::create_dir(&out_dir).unwrap();
    let download = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "download", &format!("/{remote_file}")])
        .arg(&out_dir)
        .output()
        .unwrap();
    assert!(
        download.status.success(),
        "download failed: {}",
        String::from_utf8_lossy(&download.stderr)
    );
    let downloaded_path = out_dir.join("sample.bin");
    let downloaded_bytes = fs::read(&downloaded_path).unwrap();
    assert_eq!(downloaded_bytes, payload);

    // 4. Download again without --force refuses to overwrite.
    let download_no_force = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "download", &format!("/{remote_file}")])
        .arg(&downloaded_path)
        .output()
        .unwrap();
    assert!(
        !download_no_force.status.success(),
        "expected overwrite without --force to fail"
    );

    // 5. Download with --force succeeds.
    let download_force = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "download", &format!("/{remote_file}")])
        .arg(&downloaded_path)
        .arg("--force")
        .output()
        .unwrap();
    assert!(
        download_force.status.success(),
        "forced download failed: {}",
        String::from_utf8_lossy(&download_force.stderr)
    );

    // 6. Delete succeeds and removes the object from listing.
    let delete = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "delete", &format!("/{remote_file}")])
        .output()
        .unwrap();
    assert!(
        delete.status.success(),
        "delete failed: {}",
        String::from_utf8_lossy(&delete.stderr)
    );

    let list_after = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "list", &format!("/{prefix}"), "--recursive"])
        .output()
        .unwrap();
    assert!(list_after.status.success());
    let list_after_stdout = String::from_utf8_lossy(&list_after.stdout);
    assert!(
        !list_after_stdout.lines().any(|line| line == remote_file),
        "deleted file still appeared in list:\n{list_after_stdout}"
    );

    // 7. Deleting missing object fails without --force and succeeds with --force.
    let delete_missing = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "delete", &format!("/{remote_file}")])
        .output()
        .unwrap();
    assert!(
        !delete_missing.status.success(),
        "expected deleting missing object without --force to fail"
    );

    let delete_missing_force = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "delete", &format!("/{remote_file}"), "--force"])
        .output()
        .unwrap();
    assert!(
        delete_missing_force.status.success(),
        "expected deleting missing object with --force to succeed: {}",
        String::from_utf8_lossy(&delete_missing_force.stderr)
    );

    // 8. Recursive directory upload preserves nested relative paths.
    let local_dir = workspace.path().join("mydir");
    fs::create_dir_all(local_dir.join("sub")).unwrap();
    fs::write(local_dir.join("root.txt"), b"root-content").unwrap();
    fs::write(local_dir.join("sub").join("nested.txt"), b"nested-content").unwrap();

    let remote_dir_target = format!("/{prefix}/mydir");
    let dir_upload = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "upload"])
        .arg(&local_dir)
        .arg(&remote_dir_target)
        .output()
        .unwrap();
    assert!(
        dir_upload.status.success(),
        "directory upload failed: {}",
        String::from_utf8_lossy(&dir_upload.stderr)
    );

    let dir_list = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "list", &remote_dir_target, "--recursive"])
        .output()
        .unwrap();
    assert!(dir_list.status.success());
    let dir_list_out = String::from_utf8_lossy(&dir_list.stdout);
    let expected_root = format!("{prefix}/mydir/root.txt");
    let expected_nested = format!("{prefix}/mydir/sub/nested.txt");
    assert!(
        dir_list_out.lines().any(|line| line == expected_root),
        "expected '{expected_root}' in:\n{dir_list_out}"
    );
    assert!(
        dir_list_out.lines().any(|line| line == expected_nested),
        "expected '{expected_nested}' in:\n{dir_list_out}"
    );

    let nested_dl = workspace.path().join("nested_downloaded.txt");
    let dl_nested = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "download", &format!("/{expected_nested}")])
        .arg(&nested_dl)
        .output()
        .unwrap();
    assert!(dl_nested.status.success());
    assert_eq!(fs::read(&nested_dl).unwrap(), b"nested-content");

    // 8b. Recursive directory download (with trailing `/`) recreates nested tree.
    let dir_dl = workspace.path().join("dl_dir");
    let download_dir = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "download", &format!("{remote_dir_target}/")])
        .arg(&dir_dl)
        .output()
        .unwrap();
    assert!(
        download_dir.status.success(),
        "directory download failed: {}",
        String::from_utf8_lossy(&download_dir.stderr)
    );
    assert_eq!(fs::read(dir_dl.join("root.txt")).unwrap(), b"root-content");
    assert_eq!(
        fs::read(dir_dl.join("sub").join("nested.txt")).unwrap(),
        b"nested-content"
    );

    // Re-downloading into same directory fails without --force and succeeds with --force.
    let download_dir_no_force = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "download", &format!("{remote_dir_target}/")])
        .arg(&dir_dl)
        .output()
        .unwrap();
    assert!(
        !download_dir_no_force.status.success(),
        "expected directory download overwrite without --force to fail"
    );

    let download_dir_force = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args([
            "devs3",
            "download",
            &format!("{remote_dir_target}/"),
            "--force",
        ])
        .arg(&dir_dl)
        .output()
        .unwrap();
    assert!(
        download_dir_force.status.success(),
        "forced directory download failed: {}",
        String::from_utf8_lossy(&download_dir_force.stderr)
    );

    // 9. Deleting the remote directory (with trailing `/`) removes all nested files.
    let delete_dir = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "delete", &format!("{remote_dir_target}/")])
        .output()
        .unwrap();
    assert!(
        delete_dir.status.success(),
        "directory delete failed: {}",
        String::from_utf8_lossy(&delete_dir.stderr)
    );

    let list_after_dir_delete = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "list", &remote_dir_target, "--recursive"])
        .output()
        .unwrap();
    assert!(list_after_dir_delete.status.success());
    assert!(
        String::from_utf8_lossy(&list_after_dir_delete.stdout)
            .trim()
            .is_empty(),
        "expected remote directory to be empty after delete"
    );

    // 10. Deleting root `/` is refused.
    let delete_root = Command::new(mydal_bin())
        .args(["--config-dir"])
        .arg(workspace.path())
        .args(["devs3", "delete", "/"])
        .output()
        .unwrap();
    assert!(
        !delete_root.status.success(),
        "expected root delete to fail"
    );
}
