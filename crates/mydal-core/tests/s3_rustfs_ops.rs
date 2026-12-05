#![cfg(feature = "rustfs-tests")]

use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use futures::{TryStreamExt, stream};
use mydal_core::config::{S3Config, StorageConfig, StorageName};
use mydal_core::operator::build_operator;
use mydal_core::ops::{
    create_directory, delete_path, list_entries, open_download_stream, stat_entry, upload_stream,
};

fn s3_endpoint() -> String {
    env::var("MYDAL_TEST_S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:9000".to_owned())
}

fn unique_prefix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("core-stream-{}-{nanos}", std::process::id())
}

#[tokio::test]
async fn streaming_ops_and_rich_listing_against_rustfs() {
    let name = StorageName::new("devs3").unwrap();
    let cfg = StorageConfig::S3(S3Config {
        bucket: "mydal-dev".to_owned(),
        region: "us-east-1".to_owned(),
        access_key_id: "rustfsadmin".to_owned(),
        secret_access_key: "rustfsadmin".to_owned(),
        endpoint: Some(s3_endpoint()),
    });
    let op = build_operator(&name, &cfg).unwrap();

    let prefix = unique_prefix();
    let dir_path = format!("/{prefix}/folder/");
    create_directory(&op, &dir_path).await.unwrap();

    // Multi-chunk deterministic payload (~512 KiB).
    let payload: Vec<u8> = (0..(512 * 1024)).map(|i| (i % 251) as u8).collect();
    let chunks: Vec<Result<Bytes, std::io::Error>> = payload
        .chunks(64 * 1024)
        .map(|slice| Ok(Bytes::copy_from_slice(slice)))
        .collect();

    let remote_file = format!("{prefix}/folder/streamed.bin");
    let written = upload_stream(&op, &format!("/{remote_file}"), stream::iter(chunks))
        .await
        .unwrap();
    assert_eq!(written, payload.len() as u64);

    let stat = stat_entry(&op, &format!("/{remote_file}")).await.unwrap();
    assert_eq!(stat.path, remote_file);
    assert_eq!(stat.name, "streamed.bin");
    assert!(!stat.is_dir);
    assert_eq!(stat.size, Some(payload.len() as u64));

    let entries = list_entries(&op, &format!("/{prefix}/folder"), false)
        .await
        .unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry.path == remote_file && entry.size == Some(payload.len() as u64))
    );

    let dl = open_download_stream(&op, &format!("/{remote_file}"))
        .await
        .unwrap();
    assert_eq!(dl.entry.size, Some(payload.len() as u64));
    let downloaded: Vec<Bytes> = dl.stream.try_collect().await.unwrap();
    let flattened: Vec<u8> = downloaded.into_iter().flat_map(|b| b.to_vec()).collect();
    assert_eq!(flattened, payload);

    assert!(
        delete_path(&op, &format!("/{prefix}/"), false)
            .await
            .unwrap()
    );
}
