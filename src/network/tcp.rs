//! TCP echo server — one task per connection.
//!
//! # How TCP servers work in tokio
//!
//! 1. [`TcpListener::bind`] listens on a port
//! 2. [`TcpListener::accept`] waits for incoming connections (async)
//! 3. Each connection is handled in its own [`tokio::spawn`] task so one slow
//!    client cannot block others
//!
//! # Testing
//!
//! ```bash
//! echo "hello" | nc localhost 9000
//! # → lynx echo: hello
//! ```

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing::{debug, error, info, instrument, warn};

use anyhow::Context;

/// Binds the TCP echo listener. Call before spawning [`serve`].
pub async fn bind(port: u16) -> anyhow::Result<TcpListener> {
    let addr = format!("0.0.0.0:{port}");
    TcpListener::bind(&addr)
        .await
        .with_context(|| format!("failed to bind tcp echo on {addr}"))
}

/// Accepts connections on a pre-bound listener.
pub async fn serve(listener: TcpListener) -> anyhow::Result<()> {
    info!(addr = %listener.local_addr()?, "tcp echo server listening");

    loop {
        let (mut socket, peer) = match listener.accept().await {
            Ok(v) => v,
            Err(e) => {
                error!(error = %e, "tcp accept failed");
                continue;
            }
        };

        tokio::spawn(async move {
            if let Err(e) = handle_connection(&mut socket, peer.to_string()).await {
                warn!(peer = %peer, error = %e, "tcp connection error");
            }
        });
    }
}

/// Reads from a single TCP stream until the client closes the connection.
///
/// The `#[instrument]` macro creates a tracing span per connection, which
/// helps correlate log lines for the same peer.
#[instrument(skip(socket), fields(peer = %peer))]
async fn handle_connection(
    socket: &mut tokio::net::TcpStream,
    peer: String,
) -> anyhow::Result<()> {
    let mut buf = [0u8; 1024];

    loop {
        let n = socket.read(&mut buf).await?;
        if n == 0 {
            debug!(peer = %peer, "tcp connection closed");
            break;
        }

        let request = String::from_utf8_lossy(&buf[..n]);
        debug!(peer = %peer, bytes = n, request = %request.trim(), "tcp received");

        let response = format!("lynx echo: {request}");
        socket.write_all(response.as_bytes()).await?;
        socket.flush().await?;
    }

    Ok(())
}
