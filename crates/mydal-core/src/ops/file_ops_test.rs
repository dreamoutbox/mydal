use std::fs;
use std::path::PathBuf;

use bytes::Bytes;
use futures::{TryStreamExt, stream};
use opendal::Operator;
use opendal::services::Memory;
use tempfile::TempDir;

use crate::ops::file_ops::collect_directory_files;
use crate::ops::{
    OpsError, create_directory, delete_path, list_entries, list_files, open_download_stream,
    stat_entry, upload_stream,
};

fn memory_operator() -> Operator {
    Operator::new(Memory::default()).unwrap()
}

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

#[tokio::test]
async fn streams_upload_download_stat_mkdir_and_list_entries() {
    let op = memory_operator();

    create_directory(&op, "/docs/sub").await.unwrap();
    assert!(create_directory(&op, "/").await.is_err());

    let chunks = vec![
        Ok::<Bytes, &str>(Bytes::from_static(b"hello ")),
        Ok(Bytes::new()),
        Ok(Bytes::from_static(b"streaming world!")),
    ];
    let written = upload_stream(&op, "/docs/sub/note.txt", stream::iter(chunks))
        .await
        .unwrap();
    assert_eq!(written, 22);

    let stat = stat_entry(&op, "/docs/sub/note.txt").await.unwrap();
    assert_eq!(stat.path, "docs/sub/note.txt");
    assert_eq!(stat.name, "note.txt");
    assert!(!stat.is_dir);
    assert_eq!(stat.size, Some(22));

    let dl = open_download_stream(&op, "/docs/sub/note.txt")
        .await
        .unwrap();
    assert_eq!(dl.entry.size, Some(22));
    let collected: Vec<Bytes> = dl.stream.try_collect().await.unwrap();
    let joined: Vec<u8> = collected.into_iter().flat_map(|b| b.to_vec()).collect();
    assert_eq!(joined, b"hello streaming world!");

    let entries = list_entries(&op, "/docs/sub", false).await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "docs/sub/note.txt");
    assert_eq!(entries[0].name, "note.txt");
    assert!(!entries[0].is_dir);

    let files = list_files(&op, "/docs", true).await.unwrap();
    assert!(files.iter().any(|p| p == "docs/sub/note.txt"));

    assert!(delete_path(&op, "/docs/", false).await.unwrap());
    let missing = open_download_stream(&op, "/docs/sub/note.txt").await;
    assert!(matches!(missing, Err(OpsError::RemoteNotFound { .. })));
}

#[tokio::test]
async fn upload_stream_reports_input_stream_error_and_aborts() {
    let op = memory_operator();
    let failing = stream::iter(vec![
        Ok(Bytes::from_static(b"partial")),
        Err("client disconnected"),
    ]);

    let err = upload_stream(&op, "/broken.bin", failing)
        .await
        .unwrap_err();
    match err {
        OpsError::StreamInput { path, message } => {
            assert_eq!(path, "broken.bin");
            assert!(message.contains("client disconnected"));
        }
        other => panic!("expected StreamInput, got {other:?}"),
    }
}
