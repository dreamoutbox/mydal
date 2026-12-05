use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::config::{
    ENV_CONFIG_DIR, ENV_COOKIE_SECURE, ENV_LISTEN, ENV_LOGIN_PASSWORD, ENV_MAX_UPLOAD_MB,
    ENV_SESSION_TTL_SECS, ENV_USE_GLOBAL_CONFIG, WebCliArgs, WebConfig,
};

fn env_lookup<'a>(map: &'a HashMap<&'a str, &'a str>) -> impl Fn(&str) -> Option<String> + 'a {
    move |key| map.get(key).map(|val| (*val).to_owned())
}

#[test]
fn requires_non_empty_login_password() {
    let cli = WebCliArgs::default();
    let empty = HashMap::new();
    assert!(WebConfig::parse(env_lookup(&empty), &cli).is_err());

    let blank = HashMap::from([(ENV_LOGIN_PASSWORD, "   ")]);
    assert!(WebConfig::parse(env_lookup(&blank), &cli).is_err());
}

#[test]
fn uses_sensible_defaults_including_10_gib_upload_limit() {
    let cli = WebCliArgs::default();
    let env = HashMap::from([(ENV_LOGIN_PASSWORD, "s3cr3t!")]);

    let cfg = WebConfig::parse(env_lookup(&env), &cli).unwrap();
    assert_eq!(cfg.login_password, "s3cr3t!");
    assert_eq!(cfg.config_dir, PathBuf::from("."));
    assert!(!cfg.use_global_config);
    assert_eq!(
        cfg.listen_addr,
        "127.0.0.1:3000".parse::<SocketAddr>().unwrap()
    );
    assert_eq!(cfg.session_ttl_secs, 86_400);
    assert!(!cfg.cookie_secure);
    assert_eq!(cfg.max_upload_mb, 10_240);
    assert_eq!(cfg.max_upload_bytes(), 10 * 1024 * 1024 * 1024);

    // Ensure Debug output redacts the login password.
    let debug = format!("{cfg:?}");
    assert!(!debug.contains("s3cr3t!"));
    assert!(debug.contains("[REDACTED]"));
}

#[test]
fn parses_env_overrides_and_cli_precedence() {
    let env = HashMap::from([
        (ENV_LOGIN_PASSWORD, "admin-pass"),
        (ENV_CONFIG_DIR, "/config"),
        (ENV_USE_GLOBAL_CONFIG, "true"),
        (ENV_LISTEN, "0.0.0.0:8080"),
        (ENV_SESSION_TTL_SECS, "3600"),
        (ENV_COOKIE_SECURE, "1"),
        (ENV_MAX_UPLOAD_MB, "2048"),
    ]);

    let cfg = WebConfig::parse(env_lookup(&env), &WebCliArgs::default()).unwrap();
    assert_eq!(cfg.config_dir, PathBuf::from("/config"));
    assert!(cfg.use_global_config);
    assert_eq!(
        cfg.listen_addr,
        "0.0.0.0:8080".parse::<SocketAddr>().unwrap()
    );
    assert_eq!(cfg.session_ttl_secs, 3600);
    assert!(cfg.cookie_secure);
    assert_eq!(cfg.max_upload_mb, 2048);

    let cli = WebCliArgs {
        config_dir: Some(PathBuf::from("./localtest")),
        listen: Some("127.0.0.1:4000".parse().unwrap()),
    };
    let overridden = WebConfig::parse(env_lookup(&env), &cli).unwrap();
    assert_eq!(overridden.config_dir, PathBuf::from("./localtest"));
    assert_eq!(
        overridden.listen_addr,
        "127.0.0.1:4000".parse::<SocketAddr>().unwrap()
    );
}

#[test]
fn rejects_invalid_env_values() {
    let cli = WebCliArgs::default();

    let bad_listen = HashMap::from([(ENV_LOGIN_PASSWORD, "pw"), (ENV_LISTEN, "not-an-addr")]);
    assert!(WebConfig::parse(env_lookup(&bad_listen), &cli).is_err());

    let bad_bool = HashMap::from([(ENV_LOGIN_PASSWORD, "pw"), (ENV_COOKIE_SECURE, "maybe")]);
    assert!(WebConfig::parse(env_lookup(&bad_bool), &cli).is_err());

    let zero_upload = HashMap::from([(ENV_LOGIN_PASSWORD, "pw"), (ENV_MAX_UPLOAD_MB, "0")]);
    assert!(WebConfig::parse(env_lookup(&zero_upload), &cli).is_err());
}
