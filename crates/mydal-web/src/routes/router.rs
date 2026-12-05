use std::time::Duration;

use topcoat::cookie::CookieLayer;
use topcoat::router::Router;
use topcoat::session::{SessionLifetime, SessionTokenStore};

use crate::app_state::AppState;
use crate::auth::AppCookieTokenStore;
use crate::routes::{dashboard, dropbox_auth, files, health, login, storages};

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
        .page(storages::new_storage_page)
        .route(storages::create_storage_submit)
        .page(storages::edit_storage_page)
        .route(storages::update_storage_submit)
        .route(storages::delete_storage_submit)
        .page(dropbox_auth::dropbox_auth_page)
        .route(dropbox_auth::dropbox_auth_submit)
        .route(files::files_client_script)
        .page(files::files_page)
        .route(files::upload_files)
        .route(files::create_directory_submit)
        .route(files::download_file)
        .route(files::download_bulk)
        .route(files::delete_remote_entry)
        .build()
}
