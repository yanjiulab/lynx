//! Application configuration: TOML loading, CLI overrides, and validation.
//!
//! # Example `lynx.toml`
//!
//! ```toml
//! [server]
//! http_port = 8080
//! tcp_port = 9000
//! udp_port = 9001
//! timer_interval_secs = 30
//! unix_socket_path = "/tmp/lynx.sock"
//! websocket_enabled = true
//! raw_socket_enabled = false
//! packet_socket_enabled = false
//! packet_interface = "lo"
//! cors_allow_origins = ["*"]
//!
//! [storage]
//! backend = "sqlite"
//!
//! [sqlite]
//! path = "lynx.db"
//!
//! [redis]
//! url = "redis://127.0.0.1:6379"
//!
//! [logging]
//! level = "info"
//! directory = "logs"
//! file_name = "lynx.log"
//! max_log_files = 7
//! ```

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::cli::{Cli, ServeArgs};

/// Selects which [`crate::store::ItemStore`] implementation to use.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StorageBackend {
    /// File-backed SQLite via [`crate::store::SqliteStore`] (default).
    #[default]
    Sqlite,
    /// Remote Redis via [`crate::store::RedisStore`].
    Redis,
}

/// Top-level configuration assembled from file + CLI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub sqlite: SqliteConfig,
    #[serde(default)]
    pub redis: RedisConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
}

/// Network ports, socket paths, and feature toggles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// HTTP REST API port ([`crate::api`]).
    pub http_port: u16,
    /// TCP echo port ([`crate::network::tcp`]).
    pub tcp_port: u16,
    /// UDP ack port ([`crate::network::udp`]).
    pub udp_port: u16,
    /// Seconds between timer ticks ([`crate::timer`]).
    pub timer_interval_secs: u64,
    /// Path for the Unix domain socket ([`crate::network::unix_socket`]).
    pub unix_socket_path: String,
    /// When true, mount `GET /ws` on the HTTP router.
    pub websocket_enabled: bool,
    /// Spawn raw ICMP socket demo (needs root / `CAP_NET_RAW`).
    pub raw_socket_enabled: bool,
    /// Spawn AF_PACKET socket demo (needs root / `CAP_NET_RAW`).
    pub packet_socket_enabled: bool,
    /// Network interface for the packet socket, e.g. `"lo"`.
    pub packet_interface: String,
    /// CORS allowed origins; `"*"` enables permissive mode.
    #[serde(default)]
    pub cors_allow_origins: Vec<String>,
}

/// Storage backend selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub backend: StorageBackend,
}

/// SQLite file path (`lynx.db` by default).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqliteConfig {
    pub path: String,
}

/// Redis connection URL.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisConfig {
    pub url: String,
}

/// Tracing / rolling log file settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub directory: String,
    pub file_name: String,
    pub max_log_files: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            http_port: 8080,
            tcp_port: 9000,
            udp_port: 9001,
            timer_interval_secs: 30,
            unix_socket_path: "/tmp/lynx.sock".into(),
            websocket_enabled: true,
            raw_socket_enabled: false,
            packet_socket_enabled: false,
            packet_interface: "lo".into(),
            cors_allow_origins: vec!["*".into()],
        }
    }
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            backend: StorageBackend::Sqlite,
        }
    }
}

impl Default for SqliteConfig {
    fn default() -> Self {
        Self {
            path: "lynx.db".into(),
        }
    }
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            url: "redis://127.0.0.1:6379".into(),
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".into(),
            directory: "logs".into(),
            file_name: "lynx.log".into(),
            max_log_files: 7,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            storage: StorageConfig::default(),
            sqlite: SqliteConfig::default(),
            redis: RedisConfig::default(),
            logging: LoggingConfig::default(),
        }
    }
}

impl AppConfig {
    /// Loads config from file / defaults, applies CLI overrides, then validates.
    ///
    /// # Arguments
    ///
    /// * `config_path` — explicit TOML path from `--config`
    /// * `cli` — global flags (log level, log dir)
    /// * `serve` — `Some` when called from the `serve` subcommand (ports, storage)
    ///
    /// # Errors
    ///
    /// Returns an error on I/O failure, TOML parse failure, or validation failure.
    pub fn load(config_path: Option<&str>, cli: &Cli, serve: Option<&ServeArgs>) -> Result<Self> {
        let mut config = if let Some(path) = config_path {
            let content = fs::read_to_string(path)
                .with_context(|| format!("failed to read config file: {path}"))?;
            toml::from_str(&content)
                .with_context(|| format!("failed to parse config file: {path}"))?
        } else if Path::new("lynx.toml").exists() {
            let content = fs::read_to_string("lynx.toml").context("failed to read default lynx.toml")?;
            toml::from_str(&content).context("failed to parse lynx.toml")?
        } else {
            Self::default()
        };

        if let Some(serve) = serve {
            if let Some(port) = serve.http_port {
                config.server.http_port = port;
            }
            if let Some(port) = serve.tcp_port {
                config.server.tcp_port = port;
            }
            if let Some(port) = serve.udp_port {
                config.server.udp_port = port;
            }
            if let Some(url) = &serve.redis_url {
                config.redis.url = url.clone();
            }
            if let Some(path) = &serve.sqlite_path {
                config.sqlite.path = path.clone();
            }
            if let Some(backend) = serve.storage_backend {
                config.storage.backend = backend;
            }
        }

        if let Some(level) = &cli.log_level {
            config.logging.level = level.clone();
        }
        if let Some(dir) = &cli.log_dir {
            config.logging.directory = dir.clone();
        }

        config.validate()?;
        Ok(config)
    }

    /// Validates configuration values before startup.
    ///
    /// Checks log level, non-zero unique ports, non-empty paths, and backend-specific
    /// requirements (SQLite path or Redis URL prefix).
    pub fn validate(&self) -> Result<()> {
        const VALID_LEVELS: &[&str] = &["trace", "debug", "info", "warn", "error"];

        if !VALID_LEVELS.contains(&self.logging.level.to_lowercase().as_str()) {
            bail!(
                "invalid log level '{}', expected one of: {}",
                self.logging.level,
                VALID_LEVELS.join(", ")
            );
        }

        if self.logging.directory.trim().is_empty() {
            bail!("logging.directory must not be empty");
        }

        if self.logging.max_log_files == 0 {
            bail!("logging.max_log_files must be greater than 0");
        }

        if self.server.timer_interval_secs == 0 {
            bail!("server.timer_interval_secs must be greater than 0");
        }

        let ports = [
            ("http_port", self.server.http_port),
            ("tcp_port", self.server.tcp_port),
            ("udp_port", self.server.udp_port),
        ];
        for (name, port) in ports {
            if port == 0 {
                bail!("server.{name} must be greater than 0");
            }
        }

        let unique: HashSet<u16> = ports.iter().map(|(_, p)| *p).collect();
        if unique.len() != ports.len() {
            bail!("server ports must be unique (http/tcp/udp)");
        }

        if self.server.unix_socket_path.trim().is_empty() {
            bail!("server.unix_socket_path must not be empty");
        }

        if self.server.packet_interface.trim().is_empty() {
            bail!("server.packet_interface must not be empty");
        }

        match self.storage.backend {
            StorageBackend::Sqlite if self.sqlite.path.trim().is_empty() => {
                bail!("sqlite.path must not be empty when storage.backend = sqlite");
            }
            StorageBackend::Redis if !self.redis.url.starts_with("redis://") => {
                bail!("redis.url must start with redis:// when storage.backend = redis");
            }
            _ => {}
        }

        Ok(())
    }

    /// Path to the PID file written by [`crate::daemon::daemonize`].
    pub fn pid_file_path(&self) -> String {
        format!("{}/lynx.pid", self.logging.directory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;

    #[test]
    fn rejects_duplicate_ports() {
        let mut config = AppConfig::default();
        config.server.tcp_port = config.server.http_port;
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_invalid_log_level() {
        let mut config = AppConfig::default();
        config.logging.level = "verbose".into();
        assert!(config.validate().is_err());
    }

    #[test]
    fn load_applies_serve_overrides() {
        let cli = Cli {
            config: None,
            log_level: None,
            log_dir: None,
            command: crate::cli::Commands::Serve(ServeArgs {
                daemon: false,
                http_port: Some(9999),
                tcp_port: None,
                udp_port: None,
                redis_url: None,
                sqlite_path: None,
                storage_backend: None,
            }),
        };
        let config = AppConfig::load(None, &cli, Some(match &cli.command {
            crate::cli::Commands::Serve(s) => s,
            _ => unreachable!(),
        }))
        .unwrap();
        assert_eq!(config.server.http_port, 9999);
    }
}
