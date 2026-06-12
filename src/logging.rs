//! Structured logging setup using the [`tracing`] ecosystem.
//!
//! # What is tracing?
//!
//! Unlike `println!`, the [`tracing`] crate attaches **structured fields** to log
//! events (key-value pairs). Downstream tools and log aggregators can filter and
//! search on those fields.
//!
//! ```rust,ignore
//! tracing::info!(user_id = 42, "login succeeded");
//! ```
//!
//! # Output targets
//!
//! This module configures **two** output layers:
//!
//! 1. **Stdout** — human-readable "pretty" format for development
//! 2. **Rolling JSON file** — one file per day, suitable for log shippers
//!
//! # Note on `Box::leak`
//!
//! The non-blocking file writer returns a **guard** that must live until program
//! exit. We intentionally leak it with [`Box::leak`] because this process runs
//! until shutdown and never tears logging down cleanly.
//!
//! [`tracing`]: https://docs.rs/tracing

use std::fs;

use anyhow::{Context, Result};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::LoggingConfig;

/// Installs the global [`tracing`] subscriber.
///
/// Call this **once**, early in startup (see [`crate::commands::serve::run`]).
/// Subsequent `tracing::info!` / `debug!` / etc. macros route through the layers
/// configured here.
///
/// # Errors
///
/// Fails if the log directory cannot be created, the log level string is invalid,
/// or the rolling file appender cannot be initialized.
///
/// # Examples
///
/// ```no_run
/// use lynx::config::LoggingConfig;
/// use lynx::logging;
///
/// let cfg = LoggingConfig::default();
/// logging::init(&cfg)?;
/// tracing::info!("logging is ready");
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn init(config: &LoggingConfig) -> Result<()> {
    fs::create_dir_all(&config.directory)
        .with_context(|| format!("failed to create log directory: {}", config.directory))?;

    let filter = EnvFilter::try_new(&config.level)
        .or_else(|_| EnvFilter::try_new("info"))
        .context("invalid log level")?;

    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(config.file_name.trim_end_matches(".log"))
        .max_log_files(config.max_log_files)
        .build(&config.directory)
        .context("failed to create rolling file appender")?;

    let (non_blocking_file, guard) = tracing_appender::non_blocking(file_appender);
    Box::leak(Box::new(guard));

    let json_file_layer = fmt::layer()
        .json()
        .with_writer(non_blocking_file)
        .with_current_span(false);

    let stdout_layer = fmt::layer()
        .with_target(true)
        .with_thread_ids(true)
        .pretty();

    tracing_subscriber::registry()
        .with(filter)
        .with(json_file_layer)
        .with(stdout_layer)
        .init();

    Ok(())
}
