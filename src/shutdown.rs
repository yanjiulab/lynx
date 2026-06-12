//! Graceful shutdown on Ctrl+C and SIGTERM.
//!
//! Used by [`crate::commands::serve::run`] to block until the operator or init
//! system requests shutdown. On Unix both signals are listened to concurrently
//! via `tokio::select!`.

use anyhow::Context;

/// Waits until the process receives **Ctrl+C** or **SIGTERM** (Unix only).
///
/// # Examples
///
/// ```no_run
/// # async fn demo() -> anyhow::Result<()> {
/// lynx::shutdown::wait_for_shutdown().await?;
/// tracing::info!("shutting down");
/// # Ok(())
/// # }
/// ```
pub async fn wait_for_shutdown() -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        let mut sigterm = signal(SignalKind::terminate()).context("failed to listen for SIGTERM")?;

        tokio::select! {
            res = tokio::signal::ctrl_c() => {
                res.context("failed to listen for ctrl-c")?;
            }
            _ = sigterm.recv() => {}
        }
    }

    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c()
            .await
            .context("failed to listen for ctrl-c")?;
    }

    Ok(())
}
