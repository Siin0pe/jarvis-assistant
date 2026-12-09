//! The orchestrator as the update sees the turns (JAR-36): an install runs
//! between two turns, never during one.

use async_trait::async_trait;
use futures::future::BoxFuture;

use super::Orchestrator;
use crate::update::Turns;

#[async_trait]
impl Turns for Orchestrator {
    /// Holds `running`, the lock every turn starts under, while `work` runs:
    /// a turn that is submitted meanwhile waits for it to end, and none is
    /// cut.
    async fn between_turns(&self, work: BoxFuture<'_, ()>) -> bool {
        let running = self.running.lock().await;
        if running
            .as_ref()
            .is_some_and(super::running::Running::is_live)
        {
            return false;
        }
        work.await;
        drop(running);
        true
    }
}
