//! `lynx status` and `lynx stop` — PID file management.
//!
//! Both commands read `{logging.directory}/lynx.pid` written by
//! [`crate::daemon::daemonize`]. `status` sends signal `0` to test existence;
//! `stop` sends `SIGTERM` for graceful shutdown.

use std::fs;
use std::process;

use anyhow::{Context, Result, bail};
use nix::errno::Errno;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;

use crate::cli::Cli;
use crate::config::AppConfig;

/// `lynx status` — prints whether the daemon process is alive.
pub fn run(cli: &Cli) -> Result<()> {
    let config = AppConfig::load(cli.config.as_deref(), cli, None)?;
    let pid = read_pid(&config)?;

    match kill(Pid::from_raw(pid), None) {
        Ok(()) => {
            println!("lynx is running (pid {pid})");
            Ok(())
        }
        Err(Errno::ESRCH) => {
            println!("lynx is not running (stale pid file?)");
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

/// Reads the PID from the configured PID file.
pub fn read_pid(config: &AppConfig) -> Result<i32> {
    let path = config.pid_file_path();
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("failed to read pid file: {path}"))?;
    raw.trim()
        .parse::<i32>()
        .with_context(|| format!("invalid pid in {path}"))
}

/// `lynx stop` — sends SIGTERM to the daemon (refuses to kill itself).
pub fn stop(cli: &Cli) -> Result<()> {
    let config = AppConfig::load(cli.config.as_deref(), cli, None)?;
    let pid = match read_pid(&config) {
        Ok(pid) => pid,
        Err(_) => {
            println!("lynx is not running (no pid file)");
            return Ok(());
        }
    };

    if pid == process::id() as i32 {
        bail!("refusing to stop the current process");
    }

    match kill(Pid::from_raw(pid), Signal::SIGTERM) {
        Ok(()) => {
            println!("sent SIGTERM to lynx (pid {pid})");
            Ok(())
        }
        Err(Errno::ESRCH) => {
            println!("lynx is not running (pid {pid})");
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}
