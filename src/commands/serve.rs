//! `lynx serve` — loads config, binds ports, spawns background tasks, waits for shutdown.
//!
//! # Startup model (fail-fast)
//!
//! 1. **Single-instance check** — refuse to start if the PID file points to a live process
//! 2. **Eager bind** — HTTP / TCP / UDP / Unix sockets are bound in the main task *before*
//!    any `tokio::spawn`; `EADDRINUSE` surfaces immediately with `?`
//! 3. **Spawn + monitor** — background tasks receive pre-bound listeners; if any exits with
//!    an error, the whole process shuts down
//!
//! Only after every bind succeeds does the log line `all services started` appear.

use std::future::Future;
use std::pin::Pin;

use anyhow::Context;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tracing::{error, info};

use crate::api::AppState;
use crate::cli::{Cli, ServeArgs};
use crate::commands::instance::{self, PidFileGuard};
use crate::config::AppConfig;
use crate::shutdown;
use crate::store::create_store;

type BoxResult = Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>;

/// Runs the full Lynx daemon until Ctrl+C, SIGTERM, or a service failure.
pub async fn run(cli: &Cli, args: &ServeArgs) -> anyhow::Result<()> {
    let config = AppConfig::load(cli.config.as_deref(), cli, Some(args))?;
    instance::ensure_single_instance(&config)?;

    crate::logging::init(&config.logging)?;

    info!(version = env!("CARGO_PKG_VERSION"), "lynx starting");

    if args.daemon {
        crate::daemon::daemonize(&config.logging.directory)?;
        info!("daemonized, continuing in background");
    }

    // Held until `run` returns so `status` / `stop` can find us (foreground only).
    let _pid_guard = if !args.daemon {
        Some(PidFileGuard::acquire(&config)?)
    } else {
        None
    };

    let store = create_store(&config)
        .await
        .context("failed to initialize storage")?;

    let (event_tx, _) = broadcast::channel(64);
    let state = AppState {
        store,
        events: event_tx.clone(),
    };

    let cfg = config.server.clone();

    // --- Eager bind: errors propagate to the caller immediately ---
    let http_listener = crate::api::bind(cfg.http_port)
        .await
        .context("http api")?;
    let tcp_listener = crate::network::tcp::bind(cfg.tcp_port)
        .await
        .context("tcp echo")?;
    let udp_socket = crate::network::udp::bind(cfg.udp_port)
        .await
        .context("udp")?;

    #[cfg(unix)]
    let unix_listener = crate::network::unix_socket::bind(&cfg.unix_socket_path)
        .context("unix domain socket")?;
    #[cfg(unix)]
    let unix_path = cfg.unix_socket_path.clone();

    let (fail_tx, mut fail_rx) = tokio::sync::mpsc::channel::<anyhow::Error>(1);

    let mut handles: Vec<JoinHandle<()>> = Vec::new();

    spawn_monitored(
        &mut handles,
        &fail_tx,
        Box::pin(crate::network::tcp::serve(tcp_listener)),
    );
    spawn_monitored(
        &mut handles,
        &fail_tx,
        Box::pin(crate::network::udp::serve(udp_socket)),
    );
    spawn_monitored(
        &mut handles,
        &fail_tx,
        Box::pin(crate::timer::run(
            cfg.timer_interval_secs,
            event_tx.clone(),
        )),
    );
    spawn_monitored(
        &mut handles,
        &fail_tx,
        Box::pin(crate::api::serve(
            http_listener,
            state.clone(),
            config.clone(),
        )),
    );

    #[cfg(unix)]
    spawn_monitored(
        &mut handles,
        &fail_tx,
        Box::pin(crate::network::unix_socket::serve(
            unix_listener,
            unix_path,
        )),
    );

    #[cfg(unix)]
    {
        if cfg.raw_socket_enabled {
            spawn_monitored(
                &mut handles,
                &fail_tx,
                Box::pin(crate::network::raw_socket::run()),
            );
        }

        if cfg.packet_socket_enabled {
            spawn_monitored(
                &mut handles,
                &fail_tx,
                Box::pin(crate::network::packet_socket::run(
                    cfg.packet_interface.clone(),
                )),
            );
        }
    }

    info!(
        http_port = cfg.http_port,
        tcp_port = cfg.tcp_port,
        udp_port = cfg.udp_port,
        backend = ?config.storage.backend,
        "all services started"
    );

    tokio::select! {
        res = shutdown::wait_for_shutdown() => {
            res?;
            info!("shutdown signal received, stopping services");
        }
        Some(err) = fail_rx.recv() => {
            error!(error = %err, "service failed, shutting down");
            for handle in handles {
                handle.abort();
            }
            return Err(err.context("a background service exited with an error"));
        }
    }

    for handle in handles {
        handle.abort();
    }

    Ok(())
}

fn spawn_monitored(
    handles: &mut Vec<JoinHandle<()>>,
    fail_tx: &tokio::sync::mpsc::Sender<anyhow::Error>,
    future: BoxResult,
) {
    let fail_tx = fail_tx.clone();
    handles.push(tokio::spawn(async move {
        match future.await {
            Ok(()) => {
                let _ = fail_tx
                    .send(anyhow::anyhow!("service exited unexpectedly"))
                    .await;
            }
            Err(err) => {
                let _ = fail_tx.send(err).await;
            }
        }
    }));
}
