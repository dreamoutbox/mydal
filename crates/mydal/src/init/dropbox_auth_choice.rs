use std::fmt;

/// Auth setup method offered when configuring a Dropbox storage in `mydal init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropboxAuthChoice {
    AuthorizeNow,
    PasteRefreshToken,
}

impl fmt::Display for DropboxAuthChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuthorizeNow => f.write_str("Authorize in browser now (recommended)"),
            Self::PasteRefreshToken => f.write_str("Paste existing refresh token"),
        }
    }
}
