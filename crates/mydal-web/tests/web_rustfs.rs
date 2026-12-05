#![cfg(feature = "rustfs-tests")]

use std::env;
use std::io::{Cursor, Read as _};
use std::time::{SystemTime, UNIX_EPOCH};

use mydal_core::manager::StorageManager;
use mydal_web::app_state::AppState;
use mydal_web::config::{WebCliArgs, WebConfig};
use mydal_web::routes::build_router;
use mydal_web::url_encode::encode_query_value;
use tempfile::TempDir;
use topcoat::router::header;
use topcoat::router::request::Request;
use topcoat::router::{Body, StatusCode, to_bytes};
use zip::ZipArchive;

fn s3_endpoint() -> String {
    env::var("MYDAL_TEST_S3_ENDPOINT").unwrap_or_else(|_| "http://127.0.0.1:9000".to_owned())
}

fn unique_prefix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("web-itest-{}-{nanos}", std::process::id())
}

#[tokio::test]
async fn web_e2e_login_storage_management_and_file_crud_against_rustfs() {
    let dir = TempDir::new().unwrap();
    let config = WebConfig::parse(
        |key| match key {
            "MYDAL_WEB_LOGIN_PASSWORD" => Some("web-test-secret".to_owned()),
            "MYDAL_CONFIG_DIR" => Some(dir.path().to_string_lossy().into_owned()),
            _ => None,
        },
        &WebCliArgs::default(),
    )
    .unwrap();
    let manager = StorageManager::from_dir(dir.path()).unwrap();
    let router = build_router(AppState::new(manager, config));

    // 1. Login and capture session cookie.
    let login_req = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("password=web-test-secret&next=%2F"))
        .unwrap();
    let login_resp = router.handle(login_req).await;
    assert_eq!(login_resp.status(), StatusCode::SEE_OTHER);
    let cookie = login_resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .trim()
        .to_owned();

    // 2. Add S3 storage pointing at RustFS via web form.
    let endpoint = s3_endpoint();
    let create_body = format!(
        "kind=s3&name=devs3&config_file=mydal.dev.toml&bucket=mydal-dev&region=us-east-1&endpoint={}&access_key_id=rustfsadmin&secret_access_key=rustfsadmin",
        encode_query_value(&endpoint)
    );
    let create_req = Request::builder()
        .method("POST")
        .uri("/storages/new")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(create_body))
        .unwrap();
    let create_resp = router.handle(create_req).await;
    assert_eq!(create_resp.status(), StatusCode::SEE_OTHER);
    assert!(
        create_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("/?notice=")
    );

    // 3. Connectivity check succeeds and stays on files page when return_to is set.
    let check_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/check")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("return_to=%2Fstorages%2Fdevs3%2Ffiles"))
        .unwrap();
    let check_resp = router.handle(check_req).await;
    assert_eq!(check_resp.status(), StatusCode::SEE_OTHER);
    assert!(
        check_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("/storages/devs3/files?notice=")
    );

    // 4. Create directory.
    let prefix = unique_prefix();
    let mkdir_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/mkdir")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!("prefix=&directory_name={prefix}")))
        .unwrap();
    let mkdir_resp = router.handle(mkdir_req).await;
    assert_eq!(mkdir_resp.status(), StatusCode::SEE_OTHER);
    assert!(
        mkdir_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("notice=")
    );

    // 5. Upload a multi-chunk binary payload via multipart/form-data.
    let payload: Vec<u8> = (0..(300 * 1024)).map(|i| (i % 251) as u8).collect();
    let boundary = "----MydalWebTestBoundary";
    let mut multipart_body = Vec::new();
    multipart_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"prefix\"\r\n\r\n{prefix}/\r\n"
        )
        .as_bytes(),
    );
    multipart_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"sample.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    multipart_body.extend_from_slice(&payload);
    multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let upload_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/upload")
        .header(header::COOKIE, &cookie)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(multipart_body))
        .unwrap();
    let upload_resp = router.handle(upload_req).await;
    assert_eq!(upload_resp.status(), StatusCode::SEE_OTHER);
    let upload_loc = upload_resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(
        upload_loc.contains("notice="),
        "unexpected upload redirect: {upload_loc}"
    );

    // 6. List folder in web UI and verify uploaded file appears.
    let list_req = Request::builder()
        .method("GET")
        .uri(format!("/storages/devs3/files?path={prefix}%2F"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let list_resp = router.handle(list_req).await;
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_html = String::from_utf8(
        to_bytes(list_resp.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(list_html.contains("sample.bin"));

    // 7. Unauthenticated download returns 401; authenticated download matches bytes.
    let dl_uri = format!(
        "/storages/devs3/download?path={}",
        encode_query_value(&format!("{prefix}/sample.bin"))
    );
    let unauthed_dl = Request::builder()
        .method("GET")
        .uri(&dl_uri)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router.handle(unauthed_dl).await.status(),
        StatusCode::UNAUTHORIZED
    );

    let authed_dl = Request::builder()
        .method("GET")
        .uri(&dl_uri)
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let dl_resp = router.handle(authed_dl).await;
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let disposition = dl_resp
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(disposition.contains("attachment"));
    assert!(disposition.contains("sample.bin"));

    let dl_bytes = to_bytes(dl_resp.into_body(), 1024 * 1024).await.unwrap();
    assert_eq!(dl_bytes.as_ref(), payload.as_slice());

    // 7b. Upload a nested file to test bulk ZIP download of file + directory.
    let nested_payload = b"nested-zip-payload";
    let mut nested_multipart = Vec::new();
    nested_multipart.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"prefix\"\r\n\r\n{prefix}/sub/\r\n"
        )
        .as_bytes(),
    );
    nested_multipart.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"nested.txt\"\r\nContent-Type: text/plain\r\n\r\n"
        )
        .as_bytes(),
    );
    nested_multipart.extend_from_slice(nested_payload);
    nested_multipart.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let nested_upload_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/upload")
        .header(header::COOKIE, &cookie)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(nested_multipart))
        .unwrap();
    assert_eq!(
        router.handle(nested_upload_req).await.status(),
        StatusCode::SEE_OTHER
    );

    // Single-file bulk download streams raw file directly (not zipped).
    let bulk_single_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/download-bulk")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!(
            "prefix={}&targets={}",
            encode_query_value(&format!("{prefix}/")),
            encode_query_value(&format!("{prefix}/sample.bin"))
        )))
        .unwrap();
    let bulk_single_resp = router.handle(bulk_single_req).await;
    assert_eq!(bulk_single_resp.status(), StatusCode::OK);
    let bulk_single_bytes = to_bytes(bulk_single_resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(bulk_single_bytes.as_ref(), payload.as_slice());

    // Multi-target (file + directory) bulk download returns a valid ZIP archive.
    let bulk_zip_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/download-bulk")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!(
            "prefix={}&targets={}&targets={}",
            encode_query_value(&format!("{prefix}/")),
            encode_query_value(&format!("{prefix}/sample.bin")),
            encode_query_value(&format!("{prefix}/sub/"))
        )))
        .unwrap();
    let bulk_zip_resp = router.handle(bulk_zip_req).await;
    assert_eq!(bulk_zip_resp.status(), StatusCode::OK);
    assert_eq!(
        bulk_zip_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/zip")
    );
    let zip_bytes = to_bytes(bulk_zip_resp.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes.to_vec())).unwrap();
    let mut sample_buf = Vec::new();
    archive
        .by_name("sample.bin")
        .unwrap()
        .read_to_end(&mut sample_buf)
        .unwrap();
    assert_eq!(sample_buf, payload);

    let mut nested_buf = Vec::new();
    archive
        .by_name("sub/nested.txt")
        .unwrap()
        .read_to_end(&mut nested_buf)
        .unwrap();
    assert_eq!(nested_buf.as_slice(), nested_payload);

    // 8. Recursively delete test directory via POST /storages/devs3/files/delete.
    let delete_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/files/delete")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!("prefix=&target={prefix}%2F")))
        .unwrap();
    let delete_resp = router.handle(delete_req).await;
    assert_eq!(delete_resp.status(), StatusCode::SEE_OTHER);
    assert!(
        delete_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("notice=")
    );

    // Confirm file no longer exists (404 on download).
    let after_del_dl = Request::builder()
        .method("GET")
        .uri(&dl_uri)
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router.handle(after_del_dl).await.status(),
        StatusCode::NOT_FOUND
    );
}
