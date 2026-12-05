use mydal_core::manager::StorageManager;
use tempfile::TempDir;
use topcoat::router::header;
use topcoat::router::request::Request;
use topcoat::router::response::Response;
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
