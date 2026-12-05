use mydal_core::manager::StorageManager;
use tempfile::TempDir;
use topcoat::router::request::Request;
use topcoat::router::{Body, StatusCode};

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
