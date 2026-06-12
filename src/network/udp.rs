//! UDP datagram server — connectionless request/response.
//!
//! # TCP vs UDP (beginner note)
//!
//! - **TCP** — reliable, ordered stream; one connection per client
//! - **UDP** — individual packets ("datagrams"); no persistent connection
//!
//! UDP fits lightweight probes, metrics, or protocols where occasional loss is OK.
//!
//! # Testing
//!
//! ```bash
//! echo "ping" | nc -u localhost 9001
//! # → lynx udp ack: ping
//! ```

use tokio::net::UdpSocket;
use tracing::{debug, error, info, instrument, warn};

use anyhow::Context;

/// Binds the UDP socket. Call before spawning [`serve`].
pub async fn bind(port: u16) -> anyhow::Result<UdpSocket> {
    let addr = format!("0.0.0.0:{port}");
    UdpSocket::bind(&addr)
        .await
        .with_context(|| format!("failed to bind udp on {addr}"))
}

/// Receives datagrams on a pre-bound socket.
pub async fn serve(socket: UdpSocket) -> anyhow::Result<()> {
    info!(addr = %socket.local_addr()?, "udp server listening");

    let mut buf = [0u8; 2048];

    loop {
        match socket.recv_from(&mut buf).await {
            Ok((len, peer)) => {
                if let Err(e) = handle_datagram(&socket, &buf[..len], peer).await {
                    warn!(%peer, error = %e, "udp handle error");
                }
            }
            Err(e) => {
                error!(error = %e, "udp recv failed");
            }
        }
    }
}

/// Sends one reply datagram back to `peer`.
#[instrument(skip(socket, data), fields(peer = %peer))]
async fn handle_datagram(
    socket: &UdpSocket,
    data: &[u8],
    peer: std::net::SocketAddr,
) -> anyhow::Result<()> {
    let message = String::from_utf8_lossy(data);
    debug!(bytes = data.len(), message = %message.trim(), "udp received");

    let response = format!("lynx udp ack: {message}");
    socket.send_to(response.as_bytes(), peer).await?;
    Ok(())
}
