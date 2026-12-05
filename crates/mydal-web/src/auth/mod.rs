//! Password verification, in-memory session storage, cookie token transport,
//! login rate limiting, and route authentication guards.

mod cookie_token_store;
mod guard;
mod login_rate_limiter;
mod password_verifier;
mod session_store;

#[cfg(test)]
mod guard_test;
#[cfg(test)]
mod login_rate_limiter_test;
#[cfg(test)]
mod password_verifier_test;
#[cfg(test)]
mod session_store_test;

pub use cookie_token_store::AppCookieTokenStore;
pub use guard::{
    client_key, is_authenticated, require_api_auth, require_page_auth, sanitize_next_path,
};
pub use login_rate_limiter::LoginRateLimiter;
pub use password_verifier::PasswordVerifier;
pub use session_store::InMemorySessionStore;
