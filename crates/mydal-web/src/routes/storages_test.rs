use std::fs;

use mydal_core::config::{ConfigFile, StorageConfig, StorageName};
use mydal_core::manager::StorageManager;
use tempfile::TempDir;
use topcoat::router::header;
use topcoat::router::request::Request;
use topcoat::router::{Body, Router, StatusCode, to_bytes};

use crate::app_state::AppState;
use crate::config::{WebCliArgs, WebConfig};
use crate::routes::build_router;

fn setup_router(dir: &TempDir) -> Router {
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
    build_router(AppState::new(manager, config))
}

async fn sign_in(router: &Router) -> String {
    let req = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("password=test-password&next=%2F"))
        .unwrap();
    let resp = router.handle(req).await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    resp.headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .trim()
        .to_owned()
}

#[tokio::test]
async fn creates_edits_preserves_secrets_and_deletes_s3_storage() {
    let dir = TempDir::new().unwrap();
    let router = setup_router(&dir);
    let cookie = sign_in(&router).await;

    // 1. Create S3 storage in mydal.dev.toml.
    let create_req = Request::builder()
        .method("POST")
        .uri("/storages/new")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "kind=s3&name=devs3&config_file=mydal.dev.toml&bucket=b1&region=us-east-1&endpoint=http%3A%2F%2Flocalhost%3A9000&access_key_id=AKIA1&secret_access_key=INITIAL_SECRET",
        ))
        .unwrap();
    let create_resp = router.handle(create_req).await;
    assert_eq!(create_resp.status(), StatusCode::SEE_OTHER);
    let create_loc = create_resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(create_loc.starts_with("/?notice="));

    // 2. GET edit page never exposes the stored secret.
    let edit_get = Request::builder()
        .method("GET")
        .uri("/storages/devs3/edit")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let edit_html = String::from_utf8(
        to_bytes(router.handle(edit_get).await.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(edit_html.contains("b1"));
    assert!(!edit_html.contains("INITIAL_SECRET"));

    // 3. Edit non-secret fields leaving secret_access_key blank preserves INITIAL_SECRET.
    let edit_post = Request::builder()
        .method("POST")
        .uri("/storages/devs3/edit")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "kind=s3&bucket=b2&region=eu-west-1&endpoint=&access_key_id=AKIA2&secret_access_key=",
        ))
        .unwrap();
    let edit_resp = router.handle(edit_post).await;
    assert_eq!(edit_resp.status(), StatusCode::SEE_OTHER);
    let parsed = ConfigFile::load(&dir.path().join("mydal.dev.toml")).unwrap();
    let devs3 = StorageName::new("devs3").unwrap();
    match &parsed.storage[&devs3] {
        StorageConfig::S3(cfg) => {
            assert_eq!(cfg.bucket, "b2");
            assert_eq!(cfg.region, "eu-west-1");
            assert_eq!(cfg.endpoint, None);
            assert_eq!(cfg.access_key_id, "AKIA2");
            assert_eq!(cfg.secret_access_key, "INITIAL_SECRET");
        }
        other => panic!("expected S3, got {other:?}"),
    }

    // 4. Duplicate name in another file is rejected cleanly.
    let dup_req = Request::builder()
        .method("POST")
        .uri("/storages/new")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "kind=s3&name=devs3&config_file=mydal.prod.toml&bucket=b3&region=us-east-1&access_key_id=K&secret_access_key=S",
        ))
        .unwrap();
    let dup_resp = router.handle(dup_req).await;
    assert_eq!(dup_resp.status(), StatusCode::SEE_OTHER);
    assert!(
        dup_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("error=")
    );

    // 5. Path traversal config filename is rejected.
    let traversal_req = Request::builder()
        .method("POST")
        .uri("/storages/new")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "kind=s3&name=other&config_file=..%2Fmydal.toml&bucket=b3&region=us-east-1&access_key_id=K&secret_access_key=S",
        ))
        .unwrap();
    let traversal_resp = router.handle(traversal_req).await;
    assert!(
        traversal_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("error=")
    );

    // 6. Delete requires confirm=yes, then removes the storage.
    let del_no_confirm = Request::builder()
        .method("POST")
        .uri("/storages/devs3/delete")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("confirm=no"))
        .unwrap();
    assert!(
        router
            .handle(del_no_confirm)
            .await
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("error=")
    );

    let del_confirmed = Request::builder()
        .method("POST")
        .uri("/storages/devs3/delete")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("confirm=yes"))
        .unwrap();
    let del_resp = router.handle(del_confirmed).await;
    assert!(
        del_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("/?notice=")
    );
    let parsed_after = ConfigFile::load(&dir.path().join("mydal.dev.toml")).unwrap();
    assert!(parsed_after.storage.is_empty());
}

#[tokio::test]
async fn dropbox_creation_without_refresh_token_redirects_to_oauth_page() {
    let dir = TempDir::new().unwrap();
    let router = setup_router(&dir);
    let cookie = sign_in(&router).await;

    let create_req = Request::builder()
        .method("POST")
        .uri("/storages/new")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "kind=dropbox&name=mydbx&config_file=mydal.toml&app_key=MY_APP_KEY&app_secret=MY_APP_SECRET&refresh_token=",
        ))
        .unwrap();
    let resp = router.handle(create_req).await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let loc = resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(loc.starts_with("/storages/mydbx/auth?notice="));

    let auth_get = Request::builder()
        .method("GET")
        .uri("/storages/mydbx/auth")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let auth_resp = router.handle(auth_get).await;
    assert_eq!(auth_resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(auth_resp.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("https://www.dropbox.com/oauth2/authorize"));
    assert!(html.contains("client_id=MY_APP_KEY"));
    assert!(!html.contains("MY_APP_SECRET"));
}

#[cfg(unix)]
#[tokio::test]
async fn read_only_config_dir_surfaces_graceful_error_on_create() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let router = setup_router(&dir);
    let cookie = sign_in(&router).await;

    let orig = fs::metadata(dir.path()).unwrap().permissions();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();

    let req = Request::builder()
        .method("POST")
        .uri("/storages/new")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "kind=s3&name=rotest&config_file=mydal.toml&bucket=b&region=us-east-1&access_key_id=k&secret_access_key=s",
        ))
        .unwrap();
    let resp = router.handle(req).await;

    // Restore permissions before assertions so TempDir cleanup always succeeds.
    fs::set_permissions(dir.path(), orig).unwrap();

    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    // When running as non-root, writing into 0o555 fails with a clear error redirect.
    let loc = resp
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    if !dir.path().join("mydal.toml").exists() {
        assert!(loc.contains("error="));
        assert!(loc.contains("read-only"));
    }
}
