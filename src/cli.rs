//! Command-line interface with [`clap`] subcommands.
//!
//! # Subcommands
//!
//! - **`serve`** — start all network services and the HTTP API
//! - **`status`** — read the PID file and check whether the process exists
//! - **`stop`** — send SIGTERM to the running daemon
//!
//! # Global vs serve-specific flags
//!
//! Global flags (`--config`, `--log-level`, `--log-dir`) apply to every subcommand.
//! Port and storage overrides live on [`ServeArgs`] only.
//!
//! # Environment variables
//!
//! Every flag with `env = "..."` can also be set from the shell:
//!
//! ```bash
//! export LYNX_HTTP_PORT=9090
//! export LYNX_STORAGE_BACKEND=sqlite
//! cargo run -- serve
//! ```
//!
//! [`clap`]: https://docs.rs/clap

use clap::{Parser, Subcommand};

use crate::config::StorageBackend;

/// Top-level CLI parsed from `std::env::args()`.
///
/// # Examples
///
/// ```no_run
/// use clap::Parser;
/// use lynx::cli::{Cli, Commands};
///
/// // Simulates: lynx serve --http-port 9090
/// let cli = Cli::try_parse_from(["lynx", "serve", "--http-port", "9090"]).unwrap();
/// assert!(matches!(cli.command, Commands::Serve(_)));
/// ```
#[derive(Parser, Debug)]
#[command(name = "lynx", about = "Lynx demo daemon with TCP/UDP/HTTP and storage backends")]
pub struct Cli {
    /// Path to a TOML configuration file (applies to all subcommands).
    #[arg(short, long, env = "LYNX_CONFIG", global = true)]
    pub config: Option<String>,

    /// Log filter level: `trace`, `debug`, `info`, `warn`, or `error`.
    #[arg(long, env = "LYNX_LOG_LEVEL", global = true)]
    pub log_level: Option<String>,

    /// Directory where rolling JSON log files and the PID file are stored.
    #[arg(long, env = "LYNX_LOG_DIR", global = true)]
    pub log_dir: Option<String>,

    #[command(subcommand)]
    pub command: Commands,
}

/// Available subcommands.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start all network services and the HTTP API.
    Serve(ServeArgs),
    /// Check whether the daemon is running (reads PID file).
    Status,
    /// Send SIGTERM to the running daemon.
    Stop,
}

/// Flags specific to the `serve` subcommand.
#[derive(Parser, Debug)]
pub struct ServeArgs {
    /// Detach into a background process (Unix only).
    #[arg(short, long, env = "LYNX_DAEMON")]
    pub daemon: bool,

    /// HTTP REST API listen port (overrides config file).
    #[arg(long, env = "LYNX_HTTP_PORT")]
    pub http_port: Option<u16>,

    /// TCP echo server listen port (overrides config file).
    #[arg(long, env = "LYNX_TCP_PORT")]
    pub tcp_port: Option<u16>,

    /// UDP datagram server listen port (overrides config file).
    #[arg(long, env = "LYNX_UDP_PORT")]
    pub udp_port: Option<u16>,

    /// Redis connection URL (when `storage.backend = redis`).
    #[arg(long, env = "LYNX_REDIS_URL")]
    pub redis_url: Option<String>,

    /// SQLite database file path (when `storage.backend = sqlite`).
    #[arg(long, env = "LYNX_SQLITE_PATH")]
    pub sqlite_path: Option<String>,

    /// Storage backend: `sqlite` or `redis`.
    #[arg(long, env = "LYNX_STORAGE_BACKEND", value_parser = parse_storage_backend)]
    pub storage_backend: Option<StorageBackend>,
}

fn parse_storage_backend(s: &str) -> Result<StorageBackend, String> {
    match s.to_lowercase().as_str() {
        "sqlite" => Ok(StorageBackend::Sqlite),
        "redis" => Ok(StorageBackend::Redis),
        other => Err(format!("unknown storage backend '{other}', use sqlite or redis")),
    }
}
