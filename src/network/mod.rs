//! Network service demos built on tokio and axum.
//!
//! | Module | Protocol | Notes |
//! |--------|----------|-------|
//! | [`tcp`] | TCP | Echo server on configured port |
//! | [`udp`] | UDP | Datagram ack server |
//! | [`websocket`] | WebSocket | Mounted on HTTP router at `/ws` |
//! | [`unix_socket`] | Unix domain | Local IPC echo |
//! | [`raw_socket`] | Raw ICMP | Needs root; skips gracefully |
//! | [`packet_socket`] | AF_PACKET | Needs root; skips gracefully |
//!
//! All tasks run until aborted during shutdown in [`crate::commands::serve::run`].

pub mod packet_socket;
pub mod raw_socket;
pub mod tcp;
pub mod udp;
pub mod unix_socket;
pub mod websocket;
