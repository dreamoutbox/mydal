use std::env;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

use crate::config::WebCliArgs;

/// Environment variable names supported by `mydal-web`.
pub const ENV_LOGIN_PASSWORD: &str = "MYDAL_WEB_LOGIN_PASSWORD";
pub const ENV_CONFIG_DIR: &str = "MYDAL_CONFIG_DIR";
pub const ENV_USE_GLOBAL_CONFIG: &str = "MYDAL_WEB_USE_GLOBAL_CONFIG";
pub const ENV_LISTEN: &str = "MYDAL_WEB_LISTEN";
pub const ENV_SESSION_TTL_SECS: &str = "MYDAL_WEB_SESSION_TTL_SECS";
pub const ENV_COOKIE_SECURE: &str = "MYDAL_WEB_COOKIE_SECURE";
pub const ENV_MAX_UPLOAD_MB: &str = "MYDAL_WEB_MAX_UPLOAD_MB";

const DEFAULT_LISTEN_PORT: u16 = 3000;
const DEFAULT_SESSION_TTL_SECS: u64 = 24 * 60 * 60;
const DEFAULT_MAX_UPLOAD_MB: u64 = 10 * 1024;
const BYTES_PER_MIB: u64 = 1024 * 1024;

/// Validated runtime configuration for `mydal-web`.
#[derive(Clone, PartialEq, Eq)]
pub struct WebConfig {
    pub login_password: String,
    pub config_dir: PathBuf,
    pub use_global_config: bool,
    pub listen_addr: SocketAddr,
    pub session_ttl_secs: u64,
    pub cookie_secure: bool,
    pub max_upload_mb: u64,
}

impl WebConfig {
    /// Loads configuration from process environment variables and optional CLI
    /// overrides.
    ///
    /// # Errors
    ///
    /// Returns an error if `MYDAL_WEB_LOGIN_PASSWORD` is missing/blank or if
    /// any environment variable has an invalid value.
    pub fn from_env_and_args(cli: &WebCliArgs) -> Result<Self> {
        Self::parse(|key| env::var(key).ok(), cli)
    }

    /// Parses configuration using an injectable environment lookup closure for
    /// deterministic unit testing.
    ///
    /// # Errors
    ///
    /// Returns an error if required variables are missing/blank or parsing
    /// fails.
    pub fn parse<F>(lookup_env: F, cli: &WebCliArgs) -> Result<Self>
    where
        F: Fn(&str) -> Option<String>,
    {
        let login_password = lookup_env(ENV_LOGIN_PASSWORD)
            .filter(|val| !val.trim().is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "{ENV_LOGIN_PASSWORD} must be set to a non-empty password before starting mydal-web"
                )
            })?;

        let config_dir = match cli.config_dir.as_ref() {
            Some(path) => path.clone(),
            None => lookup_env(ENV_CONFIG_DIR)
                .filter(|val| !val.trim().is_empty())
                .map_or_else(|| PathBuf::from("."), PathBuf::from),
        };

        let use_global_config = parse_bool_env(&lookup_env, ENV_USE_GLOBAL_CONFIG, false)?;

        let listen_addr = match cli.listen {
            Some(addr) => addr,
            None => match lookup_env(ENV_LISTEN).filter(|val| !val.trim().is_empty()) {
                Some(raw) => raw.trim().parse::<SocketAddr>().with_context(|| {
                    format!("invalid {ENV_LISTEN} socket address '{raw}' (expected host:port)")
                })?,
                None => SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), DEFAULT_LISTEN_PORT),
            },
        };

        let session_ttl_secs =
            parse_positive_u64_env(&lookup_env, ENV_SESSION_TTL_SECS, DEFAULT_SESSION_TTL_SECS)?;

        let cookie_secure = parse_bool_env(&lookup_env, ENV_COOKIE_SECURE, false)?;

        let max_upload_mb =
            parse_positive_u64_env(&lookup_env, ENV_MAX_UPLOAD_MB, DEFAULT_MAX_UPLOAD_MB)?;

        Ok(Self {
            login_password,
            config_dir,
            use_global_config,
            listen_addr,
            session_ttl_secs,
            cookie_secure,
            max_upload_mb,
        })
    }

    /// Maximum allowed upload body size in bytes.
    #[must_use]
    pub fn max_upload_bytes(&self) -> u64 {
        self.max_upload_mb.saturating_mul(BYTES_PER_MIB)
    }
}

impl fmt::Debug for WebConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebConfig")
            .field("login_password", &"[REDACTED]")
            .field("config_dir", &self.config_dir)
            .field("use_global_config", &self.use_global_config)
            .field("listen_addr", &self.listen_addr)
            .field("session_ttl_secs", &self.session_ttl_secs)
            .field("cookie_secure", &self.cookie_secure)
            .field("max_upload_mb", &self.max_upload_mb)
            .finish()
    }
}

fn parse_bool_env<F>(lookup_env: &F, key: &str, default: bool) -> Result<bool>
where
    F: Fn(&str) -> Option<String>,
{
    let Some(raw) = lookup_env(key) else {
        return Ok(default);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(default);
    }

    match trimmed.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => bail!("invalid boolean value '{raw}' for {key} (expected true/false)"),
    }
}

fn parse_positive_u64_env<F>(lookup_env: &F, key: &str, default: u64) -> Result<u64>
where
    F: Fn(&str) -> Option<String>,
{
    let Some(raw) = lookup_env(key) else {
        return Ok(default);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(default);
    }

    let parsed = trimmed
        .parse::<u64>()
        .with_context(|| format!("invalid integer '{raw}' for {key}"))?;
    if parsed == 0 {
        bail!("{key} must be greater than zero");
    }
    Ok(parsed)
}
