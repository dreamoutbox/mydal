use crate::dropbox::{DropboxAuthError, build_authorize_url, parse_token_response};

#[test]
fn builds_offline_authorize_url_with_encoded_client_id() {
    let url = build_authorize_url("my_app_key").unwrap();
    assert_eq!(
        url,
        "https://www.dropbox.com/oauth2/authorize?client_id=my_app_key&response_type=code&token_access_type=offline"
    );

    let encoded = build_authorize_url("key+with&chars").unwrap();
    assert!(encoded.contains("client_id=key%2Bwith%26chars"));

    assert!(matches!(
        build_authorize_url("   "),
        Err(DropboxAuthError::EmptyAppKey)
    ));
}

#[test]
fn parses_successful_token_response_and_redacts_debug() {
    let body = r#"{
        "access_token": "sl.short-lived",
        "token_type": "bearer",
        "expires_in": 14400,
        "refresh_token": "real-refresh-token"
    }"#;

    let parsed = parse_token_response(200, body).unwrap();
    assert_eq!(parsed.refresh_token, "real-refresh-token");
    assert_eq!(parsed.expires_in, Some(14400));

    let debug = format!("{parsed:?}");
    assert!(!debug.contains("real-refresh-token"));
    assert!(!debug.contains("sl.short-lived"));
}

#[test]
fn rejects_success_response_without_refresh_token() {
    let body = r#"{"access_token": "sl.only-short", "expires_in": 14400}"#;
    let err = parse_token_response(200, body).unwrap_err();
    assert!(matches!(err, DropboxAuthError::MissingRefreshToken));
}

#[test]
fn surfaces_dropbox_error_json_and_plain_text_errors() {
    let json_err = r#"{"error": "invalid_grant", "error_description": "code has expired"}"#;
    let err = parse_token_response(400, json_err).unwrap_err();
    match &err {
        DropboxAuthError::Rejected { status, message } => {
            assert_eq!(*status, 400);
            assert!(message.contains("invalid_grant"));
            assert!(message.contains("code has expired"));
        }
        other => panic!("expected Rejected, got {other:?}"),
    }

    let plain_err = parse_token_response(502, "Bad Gateway").unwrap_err();
    assert!(matches!(
        plain_err,
        DropboxAuthError::Rejected { status: 502, .. }
    ));
    assert!(plain_err.to_string().contains("Bad Gateway"));
}
