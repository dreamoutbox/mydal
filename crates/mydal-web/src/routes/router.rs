use topcoat::cookie::CookieLayer;
use topcoat::router::Router;

use crate::app_state::AppState;
use crate::routes::health;

/// Builds the Topcoat [`Router`] configured with shared [`AppState`] and all
/// registered routes.
#[must_use]
pub fn build_router(state: AppState) -> Router {
    Router::builder()
        .layer(CookieLayer::new())
        .with(state)
        .route(health::healthz)
        .build()
}
