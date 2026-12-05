use reqwest::{Client, Url};

use crate::dropbox::{DropboxAuthError, DropboxTokenResponse, parse_token_response};

const DROPBOX_AUTHORIZE_ENDPOINT: &str = "https://www.dropbox.com/oauth2/authorize";
const DROPBOX_TOKEN_ENDPOINT: &str = "https://api.dropboxapi.com/oauth2/token";

/// Builds the Dropbox OAuth 2 offline authorization URL for the given `app_key`.
///
/// # Errors
///
/// Returns [`DropboxAuthError::EmptyAppKey`] if `app_key` is blank.
pub fn build_authorize_url(app_key: &str) -> Result<String, DropboxAuthError> {
    let trimmed = app_key.trim();
    if trimmed.is_empty() {
        return Err(DropboxAuthError::EmptyAppKey);
    }

    let url = Url::parse_with_params(
        DROPBOX_AUTHORIZE_ENDPOINT,
        [
            ("client_id", trimmed),
            ("response_type", "code"),
            ("token_access_type", "offline"),
        ],
    )
    .map_err(|err| DropboxAuthError::InvalidUrl(err.to_string()))?;

    Ok(url.into())
}

/// Exchanges a user-pasted Dropbox authorization code for an offline refresh
/// token via `https://api.dropboxapi.com/oauth2/token`.
///
/// # Errors
///
/// Returns [`DropboxAuthError`] if inputs are blank, the HTTP request fails,
/// Dropbox rejects the exchange, or the response omits `refresh_token`.
pub async fn exchange_authorization_code(
    app_key: &str,
    app_secret: &str,
    code: &str,
) -> Result<DropboxTokenResponse, DropboxAuthError> {
    let app_key = app_key.trim();
    let app_secret = app_secret.trim();
    let code = code.trim();

    if app_key.is_empty() {
        return Err(DropboxAuthError::EmptyAppKey);
    }
    if app_secret.is_empty() {
        return Err(DropboxAuthError::EmptyAppSecret);
    }
    if code.is_empty() {
        return Err(DropboxAuthError::EmptyCode);
    }

    let client = Client::new();
    let response = client
        .post(DROPBOX_TOKEN_ENDPOINT)
        .form(&[
            ("code", code),
            ("grant_type", "authorization_code"),
            ("client_id", app_key),
            ("client_secret", app_secret),
        ])
        .send()
        .await?;

    let status = response.status().as_u16();
    let body = response.text().await?;
    parse_token_response(status, &body)
}
