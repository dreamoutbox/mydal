use std::fmt;

use serde::Deserialize;

use crate::dropbox::DropboxAuthError;

/// Subset of the Dropbox `/oauth2/token` JSON response needed by `mydal`.
#[derive(Clone, PartialEq, Eq)]
pub struct DropboxTokenResponse {
    pub refresh_token: String,
    pub access_token: Option<String>,
    pub expires_in: Option<u64>,
}

impl fmt::Debug for DropboxTokenResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DropboxTokenResponse")
            .field("refresh_token", &"[REDACTED]")
            .field(
                "access_token",
                &self.access_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_in", &self.expires_in)
            .finish()
    }
}

#[derive(Deserialize)]
struct RawTokenSuccess {
    refresh_token: Option<String>,
    access_token: Option<String>,
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct RawTokenError {
    error: Option<String>,
    error_description: Option<String>,
}

/// Parses the HTTP status code and response body returned by Dropbox's
/// `/oauth2/token` endpoint.
///
/// # Errors
///
/// Returns [`DropboxAuthError::Rejected`] on non-2xx responses,
/// [`DropboxAuthError::ParseResponse`] on malformed JSON, or
/// [`DropboxAuthError::MissingRefreshToken`] if no refresh token was issued.
pub fn parse_token_response(
    status_code: u16,
    body: &str,
) -> Result<DropboxTokenResponse, DropboxAuthError> {
    if !(200..300).contains(&status_code) {
        let message = format_error_body(body);
        return Err(DropboxAuthError::Rejected {
            status: status_code,
            message,
        });
    }

    let parsed: RawTokenSuccess = serde_json::from_str(body)
        .map_err(|err| DropboxAuthError::ParseResponse(err.to_string()))?;

    let refresh_token = parsed
        .refresh_token
        .filter(|token| !token.trim().is_empty())
        .ok_or(DropboxAuthError::MissingRefreshToken)?;

    Ok(DropboxTokenResponse {
        refresh_token,
        access_token: parsed.access_token,
        expires_in: parsed.expires_in,
    })
}

fn format_error_body(body: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<RawTokenError>(body) {
        match (parsed.error, parsed.error_description) {
            (Some(code), Some(desc)) if !desc.trim().is_empty() => format!("{code}: {desc}"),
            (Some(code), _) => code,
            (None, Some(desc)) if !desc.trim().is_empty() => desc,
            _ => body.trim().to_owned(),
        }
    } else {
        body.trim().to_owned()
    }
}
