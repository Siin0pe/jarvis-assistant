//! tokio's paused clock, for the timer tests.

use std::time::Duration;

/// Moves tokio's paused clock by `ms` and lets the tasks woken run.
pub(crate) async fn after(ms: u64) {
    tokio::time::advance(Duration::from_millis(ms)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}
