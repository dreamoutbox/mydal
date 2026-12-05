use std::time::Duration;

use topcoat::cookie::CookieLayer;
use topcoat::router::Router;
use topcoat::session::{SessionLifetime, SessionTokenStore};

use crate::app_state::AppState;
use crate::auth::AppCookieTokenStore;
use crate::routes::{dashboard, health, login};

/// Builds the Topcoat [`Router`] configured with shared [`AppState`], cookie
/// sessions, and all registered routes.
#[must_use]
pub fn build_router(state: AppState) -> Router {
    let cookie_secure = state.config.cookie_secure;
    let session_ttl = Duration::from_secs(state.config.session_ttl_secs);

    Router::builder()
        .layer(CookieLayer::new())
        .with(SessionTokenStore::new(AppCookieTokenStore::new(
            cookie_secure,
        )))
        .with(SessionLifetime(session_ttl))
        .with(state)
        .route(health::healthz)
        .page(login::login_page)
        .route(login::login_submit)
        .route(login::logout_submit)
        .page(dashboard::home_page)
        .route(dashboard::reload_storages)
        .route(dashboard::check_storage)
        .build()
}
