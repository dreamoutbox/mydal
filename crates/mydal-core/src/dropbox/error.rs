use thiserror::Error;

/// Errors returned while running the Dropbox OAuth 2 authorization flow.
#[derive(Debug, Error)]
pub enum DropboxAuthError {
    #[error("Dropbox app key must not be empty")]
    EmptyAppKey,

    #[error("Dropbox app secret must not be empty")]
    EmptyAppSecret,

    #[error("authorization code must not be empty")]
    EmptyCode,

    #[error("failed to construct Dropbox authorize URL: {0}")]
    InvalidUrl(String),

    #[error("failed to contact Dropbox token endpoint: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Dropbox rejected token exchange (HTTP {status}): {message}")]
    Rejected { status: u16, message: String },

    #[error("failed to parse Dropbox token response: {0}")]
    ParseResponse(String),

    #[error(
        "Dropbox response did not include a refresh_token; ensure 'token_access_type=offline' was used"
    )]
    MissingRefreshToken,
}
