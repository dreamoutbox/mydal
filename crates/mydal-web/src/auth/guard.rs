use std::time::SystemTime;

use topcoat::Result;
use topcoat::context::Cx;
use topcoat::router::error::{redirect, unauthorized};
use topcoat::router::request::{headers, uri};
use topcoat::session;

use crate::app_state::app_state;
use crate::url_encode::encode_query_value;

/// Validates a post-login redirect target so only safe same-origin relative
/// paths are accepted (blocking open redirects such as `//evil.com` or
/// `https://evil.com`).
#[must_use]
pub fn sanitize_next_path(next: Option<&str>) -> String {
    let Some(raw) = next else {
        return "/".to_owned();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed.starts_with('/')
        || trimmed.starts_with("//")
        || trimmed.starts_with("/\\")
        || trimmed.contains('\\')
        || trimmed.contains('\r')
        || trimmed.contains('\n')
        || trimmed == "/login"
        || trimmed.starts_with("/login?")
    {
        return "/".to_owned();
    }
    trimmed.to_owned()
}

/// Derives a best-effort rate-limiting client key from proxy headers, falling
/// back to a shared bucket when running without a reverse proxy.
#[must_use]
pub fn client_key(cx: &Cx) -> String {
    let req_headers = headers(cx);
    if let Some(forwarded) = req_headers
        .get("x-forwarded-for")
        .and_then(|val| val.to_str().ok())
        && let Some(first_ip) = forwarded.split(',').next().map(str::trim)
        && !first_ip.is_empty()
    {
        return first_ip.to_owned();
    }
    if let Some(real_ip) = req_headers
        .get("x-real-ip")
        .and_then(|val| val.to_str().ok())
        .map(str::trim)
        && !real_ip.is_empty()
    {
        return real_ip.to_owned();
    }
    "default".to_owned()
}

/// Returns `true` when the current request carries a valid, non-expired session.
///
/// # Errors
///
/// Returns an error if reading the session token from the request fails.
pub async fn is_authenticated(cx: &Cx) -> Result<bool> {
    let Some(hash) = session::token_hash(cx).await? else {
        return Ok(false);
    };
    Ok(app_state(cx).sessions.is_valid(&hash, SystemTime::now()))
}

/// Guards an HTML page route, redirecting unauthenticated users to
/// `/login?next=<current_path>`.
///
/// # Errors
///
/// Returns a redirect error to `/login` when unauthenticated.
pub async fn require_page_auth(cx: &Cx) -> Result<()> {
    if is_authenticated(cx).await? {
        return Ok(());
    }

    let current = uri(cx)
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");
    let safe_next = sanitize_next_path(Some(current));
    let login_target = if safe_next == "/" {
        "/login".to_owned()
    } else {
        format!("/login?next={}", encode_query_value(&safe_next))
    };

    Err(redirect(login_target).into())
}

/// Guards a non-page endpoint (such as file downloads or actions), returning
/// `401 Unauthorized` when unauthenticated.
///
/// # Errors
///
/// Returns an `UnauthorizedError` when unauthenticated.
pub async fn require_api_auth(cx: &Cx) -> Result<()> {
    if is_authenticated(cx).await? {
        return Ok(());
    }
    Err(unauthorized().into())
}
