//! Raw IPv4 ICMP socket demo (requires root or `CAP_NET_RAW`).
//!
//! Opens a raw socket, attempts to read up to five datagrams, then exits.
//! If permissions are insufficient the task logs a warning and returns cleanly.

use std::os::fd::AsRawFd;

use socket2::{Domain, Protocol, Socket, Type};
use tracing::{info, warn};

/// Spawns a blocking raw-socket loop on the tokio thread pool.
pub async fn run() -> anyhow::Result<()> {
    tokio::task::spawn_blocking(raw_loop).await??;
    Ok(())
}

fn raw_loop() -> anyhow::Result<()> {
    let socket = match Socket::new(Domain::IPV4, Type::RAW, Some(Protocol::ICMPV4)) {
        Ok(s) => s,
        Err(e) => {
            warn!(
                error = %e,
                "raw socket unavailable (need root or CAP_NET_RAW); skipping demo"
            );
            return Ok(());
        }
    };

    socket.set_nonblocking(true)?;
    info!("raw ICMP socket opened (demo mode, max 5 packets)");

    let fd = socket.as_raw_fd();
    let mut buf = [0u8; 1500];
    let mut received = 0u8;

    while received < 5 {
        let n = unsafe {
            libc::recv(fd, buf.as_mut_ptr().cast(), buf.len(), 0)
        };

        if n > 0 {
            received += 1;
            info!(bytes = n, packet = received, "raw socket received datagram");
        } else if n < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::WouldBlock {
                std::thread::sleep(std::time::Duration::from_millis(200));
            } else {
                warn!(error = %err, "raw socket recv error");
                break;
            }
        }
    }

    info!("raw socket demo finished");
    Ok(())
}
