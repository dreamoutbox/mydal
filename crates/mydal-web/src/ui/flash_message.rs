use topcoat::router::error::{SeeOther, see_other};

use crate::url_encode::encode_query_value;

/// One-time status banner passed across Post-Redirect-Get (PRG) transitions via
/// query parameters (`?notice=...` or `?error=...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashMessage {
    Notice(String),
    Error(String),
}

impl FlashMessage {
    /// Builds a [`FlashMessage`] from optional `notice` and `error` query values
    /// (error takes precedence when both are present).
    #[must_use]
    pub fn from_query(notice: Option<&str>, error: Option<&str>) -> Option<Self> {
        if let Some(err) = error.map(str::trim).filter(|val| !val.is_empty()) {
            return Some(Self::Error(err.to_owned()));
        }
        notice
            .map(str::trim)
            .filter(|val| !val.is_empty())
            .map(|val| Self::Notice(val.to_owned()))
    }
}

/// Appends a `notice` query parameter to `base_path` and returns a `303 See Other`
/// redirect.
#[must_use]
pub fn redirect_with_notice(base_path: &str, message: &str) -> SeeOther {
    see_other(append_query_param(base_path, "notice", message))
}

/// Appends an `error` query parameter to `base_path` and returns a `303 See Other`
/// redirect.
#[must_use]
pub fn redirect_with_error(base_path: &str, message: &str) -> SeeOther {
    see_other(append_query_param(base_path, "error", message))
}

fn append_query_param(base_path: &str, key: &str, value: &str) -> String {
    let sep = if base_path.contains('?') { '&' } else { '?' };
    format!("{base_path}{sep}{key}={}", encode_query_value(value))
}
