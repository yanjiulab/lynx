//! AF_PACKET raw socket demo (requires root or `CAP_NET_RAW`).
//!
//! Binds to a network interface (configured via `server.packet_interface`) and
//! logs up to five Ethernet frames. Skips gracefully when permissions are denied.

use tracing::{info, warn};

/// Spawns a blocking packet-socket loop on the tokio thread pool.
pub async fn run(interface: String) -> anyhow::Result<()> {
    tokio::task::spawn_blocking(move || packet_loop(interface)).await??;
    Ok(())
}

fn packet_loop(interface: String) -> anyhow::Result<()> {
    let if_index = nix::net::if_::if_nametoindex(interface.as_str())
        .map_err(|e| anyhow::anyhow!("unknown interface '{interface}': {e}"))?;

    let fd = unsafe {
        libc::socket(
            libc::AF_PACKET,
            libc::SOCK_RAW,
            (libc::ETH_P_ALL as u16).to_be() as i32,
        )
    };

    if fd < 0 {
        let err = std::io::Error::last_os_error();
        warn!(
            error = %err,
            "packet socket unavailable (need root or CAP_NET_RAW); skipping demo"
        );
        return Ok(());
    }

    let mut addr: libc::sockaddr_ll = unsafe { std::mem::zeroed() };
    addr.sll_family = libc::AF_PACKET as u16;
    addr.sll_protocol = (libc::ETH_P_ALL as u16).to_be();
    addr.sll_ifindex = if_index as i32;

    let bind_rc = unsafe {
        libc::bind(
            fd,
            (&raw const addr).cast(),
            std::mem::size_of::<libc::sockaddr_ll>() as u32,
        )
    };

    if bind_rc < 0 {
        let err = std::io::Error::last_os_error();
        warn!(error = %err, interface = %interface, "packet socket bind failed; skipping demo");
        unsafe { libc::close(fd) };
        return Ok(());
    }

    unsafe {
        libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK);
    }

    info!(interface = %interface, if_index, "packet socket listening (demo, max 5 frames)");

    let mut buf = [0u8; 2048];
    let mut received = 0u8;

    while received < 5 {
        let n = unsafe { libc::recv(fd, buf.as_mut_ptr().cast(), buf.len(), 0) };

        if n > 0 {
            received += 1;
            info!(bytes = n, frame = received, "packet socket received frame");
        } else if n < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::WouldBlock {
                std::thread::sleep(std::time::Duration::from_millis(200));
            } else {
                warn!(error = %err, "packet socket recv error");
                break;
            }
        }
    }

    unsafe { libc::close(fd) };
    info!("packet socket demo finished");
    Ok(())
}
