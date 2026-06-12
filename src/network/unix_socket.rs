//! Unix domain socket echo server for local IPC.
//!
//! # Testing
//!
//! ```bash
//! echo "hello" | nc -U /tmp/lynx.sock
//! # → lynx unix echo: hello
//! ```

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tracing::{debug, info, instrument, warn};

use anyhow::Context;

/// Binds a Unix domain socket (fails if the path is already in use).
pub fn bind(path: &str) -> anyhow::Result<UnixListener> {
    if std::path::Path::new(path).exists() {
        anyhow::bail!(
            "unix socket path already exists (is another lynx instance running?): {path}"
        );
    }
    UnixListener::bind(path)
        .with_context(|| format!("failed to bind unix socket at {path}"))
}

/// Accepts connections on a pre-bound Unix listener.
pub async fn serve(listener: UnixListener, path: String) -> anyhow::Result<()> {
    info!(path = %path, "unix domain socket listening");

    loop {
        let (mut stream, _) = match listener.accept().await {
            Ok(v) => v,
            Err(e) => {
                warn!(error = %e, "unix accept failed");
                continue;
            }
        };

        tokio::spawn(async move {
            if let Err(e) = handle_client(&mut stream).await {
                warn!(error = %e, "unix connection error");
            }
        });
    }
}

#[instrument(skip(stream))]
async fn handle_client(stream: &mut UnixStream) -> anyhow::Result<()> {
    let mut buf = [0u8; 1024];
    loop {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            debug!("unix connection closed");
            break;
        }
        let request = String::from_utf8_lossy(&buf[..n]);
        debug!(bytes = n, request = %request.trim(), "unix received");
        let response = format!("lynx unix echo: {request}");
        stream.write_all(response.as_bytes()).await?;
        stream.flush().await?;
    }
    Ok(())
}
