//! # Lynx
//!
//! Lynx is a **learning-oriented demo daemon** written in Rust. It demonstrates
//! how common production building blocks fit together in one binary:
//!
//! | Module | Technology | Purpose |
//! |--------|------------|---------|
//! | [`cli`] | clap | Subcommands: `serve`, `status`, `stop` |
//! | [`config`] | serde + TOML | File config, CLI overrides, validation |
//! | [`logging`] | tracing | Console pretty output + rolling JSON files |
//! | [`daemon`] | daemonize | Background process (`serve --daemon`) |
//! | [`commands`] | — | Subcommand entry points |
//! | [`shutdown`] | tokio | Ctrl+C and SIGTERM handling |
//! | [`store`] | sqlx / redis | Pluggable `ItemStore` trait |
//! | [`error`] | thiserror | Unified HTTP error JSON |
//! | [`network`] | tokio / axum | TCP, UDP, WebSocket, Unix, raw, packet |
//! | [`timer`] | tokio | Periodic ticks + WebSocket broadcast |
//! | [`api`] | axum + utoipa | REST CRUD, Swagger UI, CORS |
//!
//! # For Rust beginners
//!
//! Recommended reading order:
//!
//! 1. [`cli`] and [`config`] — input and validation
//! 2. [`logging`] — observability
//! 3. [`commands::serve`] — startup orchestration
//! 4. [`store`], [`api`], [`network`], [`error`] — individual features
//!
//! # Running
//!
//! ```bash
//! cargo run -- serve                  # foreground (SQLite by default)
//! cargo run -- serve --daemon         # background (Unix)
//! cargo run -- status                 # check PID file
//! cargo run -- stop                   # send SIGTERM
//! cargo run -- serve --http-port 9090 # override config
//! ```
//!
//! Swagger UI: <http://localhost:8080/swagger-ui>
//!
//! # Configuration priority
//!
//! 1. Built-in defaults — [`config::AppConfig::default`]
//! 2. `lynx.toml` in the working directory
//! 3. `--config` file path
//! 4. Global CLI flags / `LYNX_*` env vars
//! 5. `serve`-specific flags (ports, storage backend, …)
//!
//! All values are validated by [`config::AppConfig::validate`] before startup.
//!
//! # Preview documentation (rustdoc)
//!
//! ```bash
//! cargo doc --no-deps --open
//! ```
//!
//! # Architecture
//!
//! ```text
//! main
//!   └─ Cli::parse()
//!   └─ match command
//!        ├─ serve  → commands::serve::run
//!        │            ├─ AppConfig::load + validate
//!        │            ├─ logging::init
//!        │            ├─ create_store (SQLite | Redis)
//!        │            └─ tokio::spawn × N
//!        │                 ├─ network::tcp / udp / unix / raw / packet
//!        │                 ├─ timer (broadcast → WebSocket)
//!        │                 └─ api (REST + Swagger + /ws)
//!        ├─ status → commands::status::run
//!        └─ stop   → commands::status::stop
//! ```

pub mod api;
pub mod cli;
pub mod commands;
pub mod config;
pub mod daemon;
pub mod error;
pub mod logging;
pub mod network;
pub mod shutdown;
pub mod store;
pub mod timer;
