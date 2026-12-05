use crate::auth::sanitize_next_path;

#[test]
fn sanitizes_post_login_redirect_targets() {
    assert_eq!(sanitize_next_path(None), "/");
    assert_eq!(sanitize_next_path(Some("")), "/");
    assert_eq!(sanitize_next_path(Some("/")), "/");
    assert_eq!(
        sanitize_next_path(Some("/storages/devs3/files?path=docs/")),
        "/storages/devs3/files?path=docs/"
    );

    // Reject open redirects, control characters, and login loops.
    assert_eq!(sanitize_next_path(Some("https://evil.example")), "/");
    assert_eq!(sanitize_next_path(Some("//evil.example/path")), "/");
    assert_eq!(sanitize_next_path(Some("/\\evil.example")), "/");
    assert_eq!(sanitize_next_path(Some("/ok\r\nSet-Cookie: bad=1")), "/");
    assert_eq!(sanitize_next_path(Some("/login")), "/");
    assert_eq!(sanitize_next_path(Some("/login?next=/")), "/");
}
