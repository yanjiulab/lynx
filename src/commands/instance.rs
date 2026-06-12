//! Single-instance guard via PID file.

use std::fs;
use std::process;

use anyhow::{Context, Result, bail};
use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::Pid;

use crate::commands::status;
use crate::config::AppConfig;

/// Returns an error if another lynx process is already running.
pub fn ensure_single_instance(config: &AppConfig) -> Result<()> {
    match status::read_pid(config) {
        Ok(pid) => match kill(Pid::from_raw(pid), None) {
            Ok(()) => bail!("lynx already running (pid {pid})"),
            Err(Errno::ESRCH) => Ok(()),
            Err(e) => Err(e.into()),
        },
        Err(_) => Ok(()),
    }
}

/// Writes the current PID on create and removes the file on drop (foreground mode).
pub struct PidFileGuard {
    path: String,
    active: bool,
}

impl PidFileGuard {
    pub fn acquire(config: &AppConfig) -> Result<Self> {
        ensure_single_instance(config)?;

        fs::create_dir_all(&config.logging.directory).with_context(|| {
            format!(
                "failed to create log directory: {}",
                config.logging.directory
            )
        })?;

        let path = config.pid_file_path();
        fs::write(&path, process::id().to_string())
            .with_context(|| format!("failed to write pid file: {path}"))?;

        Ok(Self {
            path,
            active: true,
        })
    }
}

impl Drop for PidFileGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = fs::remove_file(&self.path);
        }
    }
}
