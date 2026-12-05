use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;

/// Optional CLI overrides for `mydal-web`.
///
/// Primary configuration is provided through `MYDAL_*` environment variables
/// for ergonomic Docker usage; CLI flags override their corresponding env vars.
#[derive(Debug, Clone, Default, Parser)]
#[command(
    name = "mydal-web",
    version,
    about = "Web interface for mydal storages"
)]
pub struct WebCliArgs {
    /// Directory containing `mydal.toml` / `mydal.<label>.toml` files.
    #[arg(long = "config-dir", value_name = "DIR")]
    pub config_dir: Option<PathBuf>,

    /// Socket address to bind the HTTP server to (e.g. `0.0.0.0:3000`).
    #[arg(long = "listen", value_name = "ADDR")]
    pub listen: Option<SocketAddr>,
}
