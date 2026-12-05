use std::fs;

use mydal_core::manager::StorageManager;
use tempfile::TempDir;
use topcoat::router::header;
use topcoat::router::request::Request;
use topcoat::router::response::Response;
use topcoat::router::{Body, StatusCode, to_bytes};

use crate::app_state::AppState;
use crate::config::{WebCliArgs, WebConfig};
use crate::routes::build_router;

fn test_state(dir: &TempDir) -> AppState {
    let config = WebConfig::parse(
        |key| match key {
            "MYDAL_WEB_LOGIN_PASSWORD" => Some("test-password".to_owned()),
            "MYDAL_CONFIG_DIR" => Some(dir.path().to_string_lossy().into_owned()),
            _ => None,
        },
        &WebCliArgs::default(),
    )
    .unwrap();
    let manager = StorageManager::from_dir(dir.path()).unwrap();
    AppState::new(manager, config)
}

fn extract_cookie_pair(resp: &Response) -> Option<String> {
    let set_cookie = resp.headers().get(header::SET_COOKIE)?.to_str().ok()?;
    let pair = set_cookie.split(';').next()?.trim();
    Some(pair.to_owned())
}

#[tokio::test]
async fn healthz_returns_200_ok_without_authentication() {
    let dir = TempDir::new().unwrap();
    let router = build_router(test_state(&dir));

    let req = Request::builder()
        .method("GET")
        .uri("/healthz")
        .body(Body::empty())
        .unwrap();
    let resp = router.handle(req).await;
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn unauthenticated_home_redirects_to_login_and_login_logout_flow_works() {
    let dir = TempDir::new().unwrap();
    let router = build_router(test_state(&dir));

    // 1. Unauthenticated GET / redirects to /login.
    let home_req = Request::builder()
        .method("GET")
        .uri("/")
        .body(Body::empty())
        .unwrap();
    let home_resp = router.handle(home_req).await;
    assert!(home_resp.status().is_redirection());
    assert_eq!(
        home_resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/login")
    );

    // 2. Wrong password redirects back to /login?error=invalid without setting a session.
    let bad_login = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("password=wrong&next=%2F"))
        .unwrap();
    let bad_resp = router.handle(bad_login).await;
    assert_eq!(bad_resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        bad_resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/login?error=invalid")
    );
    assert!(bad_resp.headers().get(header::SET_COOKIE).is_none());

    // 3. Correct password sets HttpOnly SameSite=Lax cookie and redirects to safe next target.
    let good_login = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "password=test-password&next=https%3A%2F%2Fevil.example",
        ))
        .unwrap();
    let good_resp = router.handle(good_login).await;
    assert_eq!(good_resp.status(), StatusCode::SEE_OTHER);
    // Open redirect attempt falls back to "/".
    assert_eq!(
        good_resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/")
    );
    let raw_set_cookie = good_resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(raw_set_cookie.contains("HttpOnly"));
    assert!(raw_set_cookie.contains("SameSite=Lax"));
    let cookie_pair = extract_cookie_pair(&good_resp).unwrap();

    // 4. Authenticated GET / succeeds.
    let authed_home = Request::builder()
        .method("GET")
        .uri("/")
        .header(header::COOKIE, &cookie_pair)
        .body(Body::empty())
        .unwrap();
    let authed_resp = router.handle(authed_home).await;
    assert_eq!(authed_resp.status(), StatusCode::OK);

    // 5. POST /logout revokes the session so subsequent GET / redirects again.
    let logout_req = Request::builder()
        .method("POST")
        .uri("/logout")
        .header(header::COOKIE, &cookie_pair)
        .body(Body::empty())
        .unwrap();
    let logout_resp = router.handle(logout_req).await;
    assert_eq!(logout_resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        logout_resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/login")
    );

    let after_logout = Request::builder()
        .method("GET")
        .uri("/")
        .header(header::COOKIE, &cookie_pair)
        .body(Body::empty())
        .unwrap();
    let after_logout_resp = router.handle(after_logout).await;
    assert!(after_logout_resp.status().is_redirection());
}

async fn login_cookie(router: &topcoat::router::Router) -> String {
    let login_req = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("password=test-password&next=%2F"))
        .unwrap();
    let resp = router.handle(login_req).await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    extract_cookie_pair(&resp).unwrap()
}

#[tokio::test]
async fn dashboard_renders_multiple_storages_redacts_secrets_and_reloads() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("mydal.dev.toml"),
        r#"
[storage.devs3]
type = "s3"
bucket = "dev-bucket"
region = "us-east-1"
endpoint = "http://127.0.0.1:1"
access_key_id = "AKIA_DEV_KEY"
secret_access_key = "SUPER_SECRET_S3_VALUE"
"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("mydal.toml"),
        r#"
[storage.mydropbox]
type = "dropbox"
app_key = "DBX_PUBLIC_APP_KEY"
app_secret = "SUPER_SECRET_DBX_APP"
refresh_token = "SUPER_SECRET_DBX_REFRESH"
"#,
    )
    .unwrap();

    let router = build_router(test_state(&dir));
    let cookie = login_cookie(&router).await;

    let req = Request::builder()
        .method("GET")
        .uri("/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = router.handle(req).await;
    assert_eq!(resp.status(), StatusCode::OK);

    let html_bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let html = String::from_utf8(html_bytes.to_vec()).unwrap();

    // Displays non-secret storage details and source file names.
    assert!(html.contains("devs3"));
    assert!(html.contains("dev-bucket"));
    assert!(html.contains("mydal.dev.toml"));
    assert!(html.contains("mydropbox"));
    assert!(html.contains("DBX_PUBLIC_APP_KEY"));
    assert!(html.contains("mydal.toml"));

    // Never exposes secrets or login password in rendered HTML.
    assert!(!html.contains("SUPER_SECRET_S3_VALUE"));
    assert!(!html.contains("SUPER_SECRET_DBX_APP"));
    assert!(!html.contains("SUPER_SECRET_DBX_REFRESH"));
    assert!(!html.contains("test-password"));

    // Add a third storage externally and trigger POST /storages/reload.
    fs::write(
        dir.path().join("mydal.prod.toml"),
        r#"
[storage.prods3]
type = "s3"
bucket = "prod-bucket"
region = "eu-west-1"
access_key_id = "AKIA_PROD"
secret_access_key = "PROD_SECRET"
"#,
    )
    .unwrap();

    let reload_req = Request::builder()
        .method("POST")
        .uri("/storages/reload")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let reload_resp = router.handle(reload_req).await;
    assert_eq!(reload_resp.status(), StatusCode::SEE_OTHER);
    let reload_loc = reload_resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(reload_loc.contains("notice="));
    assert!(reload_loc.contains("3"));

    let after_req = Request::builder()
        .method("GET")
        .uri("/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let after_html = String::from_utf8(
        to_bytes(router.handle(after_req).await.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(after_html.contains("prods3"));
    assert!(!after_html.contains("PROD_SECRET"));

    // Connectivity check against unreachable endpoint returns error flash without panicking.
    let check_req = Request::builder()
        .method("POST")
        .uri("/storages/devs3/check")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let check_resp = router.handle(check_req).await;
    assert_eq!(check_resp.status(), StatusCode::SEE_OTHER);
    let check_loc = check_resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(check_loc.starts_with("/?error="));

    // Connectivity check with return_to stays on the originating files page.
    let check_from_files = Request::builder()
        .method("POST")
        .uri("/storages/devs3/check")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "return_to=%2Fstorages%2Fdevs3%2Ffiles%3Fpath%3Ddocs%252F",
        ))
        .unwrap();
    let check_files_resp = router.handle(check_from_files).await;
    assert_eq!(check_files_resp.status(), StatusCode::SEE_OTHER);
    let check_files_loc = check_files_resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(
        check_files_loc.starts_with("/storages/devs3/files?path=docs%2F&error="),
        "expected redirect back to files page, got '{check_files_loc}'"
    );

    // Open-redirect return_to falls back safely to "/".
    let check_evil = Request::builder()
        .method("POST")
        .uri("/storages/devs3/check")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("return_to=https%3A%2F%2Fevil.example"))
        .unwrap();
    let check_evil_loc = router
        .handle(check_evil)
        .await
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(check_evil_loc.starts_with("/?error="));

    // Files client script asset is served with JavaScript content type.
    let js_req = Request::builder()
        .method("GET")
        .uri("/assets/files.js")
        .body(Body::empty())
        .unwrap();
    let js_resp = router.handle(js_req).await;
    assert_eq!(js_resp.status(), StatusCode::OK);
    let js_ct = js_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(js_ct.contains("javascript"));
}
