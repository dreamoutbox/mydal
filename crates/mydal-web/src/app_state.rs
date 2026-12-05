use std::sync::Arc;

use mydal_core::manager::StorageManager;
use topcoat::context::{Cx, context};

use crate::auth::{InMemorySessionStore, LoginRateLimiter, PasswordVerifier};
use crate::config::WebConfig;

/// Shared application state injected into Topcoat's request context (`Cx`).
#[derive(Clone, Debug)]
pub struct AppState {
    pub manager: Arc<StorageManager>,
    pub config: Arc<WebConfig>,
    pub password_verifier: Arc<PasswordVerifier>,
    pub sessions: Arc<InMemorySessionStore>,
    pub rate_limiter: Arc<LoginRateLimiter>,
}

impl AppState {
    /// Constructs a new [`AppState`] wrapping `manager` and `config`.
    #[must_use]
    pub fn new(manager: StorageManager, config: WebConfig) -> Self {
        let password_verifier = PasswordVerifier::new(&config.login_password);
        Self {
            manager: Arc::new(manager),
            config: Arc::new(config),
            password_verifier: Arc::new(password_verifier),
            sessions: Arc::new(InMemorySessionStore::new()),
            rate_limiter: Arc::new(LoginRateLimiter::new()),
        }
    }
}

/// Retrieves the shared [`AppState`] from the current request context.
#[must_use]
pub fn app_state(cx: &Cx) -> &AppState {
    context::<AppState>(cx)
}
