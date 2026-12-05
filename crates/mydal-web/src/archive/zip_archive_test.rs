use std::io::{Cursor, Read as _};

use bytes::Bytes;
use futures::TryStreamExt;
use opendal::Operator;
use opendal::services::Memory;
use zip::ZipArchive;

use crate::archive::{ArchiveError, archive_file_name, build_zip_archive};

fn memory_operator() -> Operator {
    Operator::new(Memory::default()).unwrap()
}

#[tokio::test]
async fn zips_selected_directories_and_files_with_relative_paths_and_deduplication() {
    let op = memory_operator();
    op.create_dir("reports/empty/").await.unwrap();
    op.write("reports/a.txt", "alpha").await.unwrap();
    op.write("reports/nested/b.txt", "bravo").await.unwrap();
    op.write("reports/other.txt", "ignored").await.unwrap();

    let targets = vec![
        "reports/a.txt".to_owned(),
        "reports/nested/".to_owned(),
        "reports/nested/b.txt".to_owned(), // duplicate inside selected dir
        "reports/empty/".to_owned(),
    ];

    let zip_dl = build_zip_archive(&op, "devs3", "reports/", &targets)
        .await
        .unwrap();
    assert_eq!(zip_dl.file_name, "reports.zip");
    assert!(zip_dl.size > 0);

    let chunks: Vec<Bytes> = zip_dl.stream.try_collect().await.unwrap();
    let raw_zip: Vec<u8> = chunks.into_iter().flat_map(|c| c.to_vec()).collect();
    assert_eq!(raw_zip.len() as u64, zip_dl.size);

    let mut archive = ZipArchive::new(Cursor::new(raw_zip)).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    names.sort();

    assert_eq!(
        names,
        vec![
            "a.txt".to_owned(),
            "empty/".to_owned(),
            "nested/b.txt".to_owned(),
        ]
    );

    let mut content_a = String::new();
    archive
        .by_name("a.txt")
        .unwrap()
        .read_to_string(&mut content_a)
        .unwrap();
    assert_eq!(content_a, "alpha");

    let mut content_b = String::new();
    archive
        .by_name("nested/b.txt")
        .unwrap()
        .read_to_string(&mut content_b)
        .unwrap();
    assert_eq!(content_b, "bravo");
}

#[tokio::test]
async fn rejects_empty_selection_and_traversal_paths() {
    let op = memory_operator();
    assert!(matches!(
        build_zip_archive(&op, "devs3", "", &[]).await,
        Err(ArchiveError::EmptySelection)
    ));
    assert!(matches!(
        build_zip_archive(&op, "devs3", "", &["../secret.txt".to_owned()]).await,
        Err(ArchiveError::InvalidPath { .. })
    ));
}

#[test]
fn chooses_sensible_archive_file_names() {
    assert_eq!(
        archive_file_name("devs3", "", &["reports/".to_owned()]),
        "reports.zip"
    );
    assert_eq!(
        archive_file_name(
            "devs3",
            "docs/2026/",
            &["docs/2026/a.txt".to_owned(), "docs/2026/b.txt".to_owned()]
        ),
        "2026.zip"
    );
    assert_eq!(
        archive_file_name("devs3", "", &["a.txt".to_owned(), "b.txt".to_owned()]),
        "devs3-files.zip"
    );
}
