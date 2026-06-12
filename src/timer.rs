//! Periodic background task with tokio timers and WebSocket broadcast.
//!
//! Demonstrates [`interval`], [`sleep`], and [`timeout`]. Each tick publishes a
//! message on the `events` channel consumed by [`crate::network::websocket`].

use tokio::sync::broadcast;
use tokio::time::{Duration, Instant, interval, sleep, timeout};
use tracing::{debug, info, warn};

/// Runs until aborted. Publishes timer messages to `events` each tick.
pub async fn run(interval_secs: u64, events: broadcast::Sender<String>) -> anyhow::Result<()> {
    let mut tick = interval(Duration::from_secs(interval_secs));
    let start = Instant::now();
    let mut tick_count: u64 = 0;

    info!(interval_secs, "timer task started");

    loop {
        tick.tick().await;
        tick_count += 1;

        let msg = format!(
            "timer tick #{tick_count}, uptime {}s",
            start.elapsed().as_secs()
        );
        info!(tick = tick_count, "periodic timer tick");
        let _ = events.send(msg);

        sleep(Duration::from_millis(100)).await;

        match timeout(Duration::from_secs(1), simulate_work()).await {
            Ok(Ok(())) => debug!(tick = tick_count, "simulated work completed"),
            Ok(Err(e)) => warn!(tick = tick_count, error = %e, "simulated work failed"),
            Err(_) => warn!(tick = tick_count, "simulated work timed out"),
        }
    }
}

async fn simulate_work() -> anyhow::Result<()> {
    sleep(Duration::from_millis(50)).await;
    Ok(())
}
