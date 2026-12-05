use std::sync::Arc;

use mydal_core::manager::StorageManager;
use topcoat::context::{Cx, context};

use crate::config::WebConfig;

/// Shared application state injected into Topcoat's request context (`Cx`).
#[derive(Clone, Debug)]
pub struct AppState {
    pub manager: Arc<StorageManager>,
    pub config: Arc<WebConfig>,
}

impl AppState {
    /// Constructs a new [`AppState`] wrapping `manager` and `config`.
    #[must_use]
    pub fn new(manager: StorageManager, config: WebConfig) -> Self {
        Self {
            manager: Arc::new(manager),
            config: Arc::new(config),
        }
    }
}

/// Retrieves the shared [`AppState`] from the current request context.
#[must_use]
pub fn app_state(cx: &Cx) -> &AppState {
    context::<AppState>(cx)
}
