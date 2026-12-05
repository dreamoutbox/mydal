//! Runtime configuration for `mydal-web`.

mod web_cli_args;
mod web_config;

#[cfg(test)]
mod web_config_test;

pub use web_cli_args::WebCliArgs;
pub use web_config::{
    ENV_CONFIG_DIR, ENV_COOKIE_SECURE, ENV_LISTEN, ENV_LOGIN_PASSWORD, ENV_MAX_UPLOAD_MB,
    ENV_SESSION_TTL_SECS, ENV_USE_GLOBAL_CONFIG, WebConfig,
};
