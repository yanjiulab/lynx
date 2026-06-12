//! Unix background process (daemon) support.
//!
//! # What is a daemon?
//!
//! A **daemon** is a long-running background process, typically started at boot
//! or by an init system. It detaches from the controlling terminal so it keeps
//! running after the shell exits.
//!
//! # Implementation
//!
//! We use the [`daemonize`] crate, which performs the classic Unix steps:
//! double-fork, new session, chdir, umask, and PID file creation.
//!
//! # Platform support
//!
//! Daemonization is **Unix-only** (Linux, macOS, etc.). It is not available on
//! Windows; attempting to use `--daemon` there will fail at runtime.
//!
//! [`daemonize`]: https://docs.rs/daemonize

use std::fs;

use anyhow::{Context, Result};
use daemonize::Daemonize;

/// Turns the current process into a background daemon.
///
/// Writes a PID file to `{log_dir}/lynx.pid` so operators can find the process
/// ID later (for example with `kill $(cat logs/lynx.pid)`).
///
/// # Arguments
///
/// * `log_dir` — directory that must exist (created if missing); also used for
///   the PID file path
///
/// # Errors
///
/// Returns an error if the directory cannot be created or the `daemonize`
/// library fails to fork/detach.
///
/// # Examples
///
/// ```no_run
/// lynx::daemon::daemonize("logs")?;
/// tracing::info!("now running in the background");
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn daemonize(log_dir: &str) -> Result<()> {
    fs::create_dir_all(log_dir)
        .with_context(|| format!("failed to create log directory: {log_dir}"))?;

    let pid_file = format!("{log_dir}/lynx.pid");

    Daemonize::new()
        .pid_file(pid_file.as_str())
        .working_directory(".")
        .umask(0o027)
        .start()
        .context("failed to daemonize process")?;

    Ok(())
}
