//! The orchestrator as the update sees the turns: an install runs
//! between two turns, never during one, and what it holds back.

use async_trait::async_trait;
use futures::future::BoxFuture;
use jarvis_protocol::CommandError;

use super::Orchestrator;
use super::running::Slot;
use crate::update::Turns;

#[async_trait]
impl Turns for Orchestrator {
    /// Marks the place of the running turn while `work` runs: a request
    /// made meanwhile is refused, and an interrupt answers at once. The lock
    /// is held from the check to the mark only.
    async fn between_turns(&self, work: BoxFuture<'_, ()>) -> bool {
        let mark = self.running.lock().await.install();
        let Some(_installing) = mark else {
            return false;
        };
        work.await;
        true
    }
}

impl Orchestrator {
    /// [`interrupt_held`](Self::interrupt_held) for a change an update
    /// being installed refuses (the conversation, the model): checked before
    /// anything is cut, under the lock the change keeps.
    pub(super) async fn interrupt_for_change(
        &self,
    ) -> Result<tokio::sync::MutexGuard<'_, Slot>, CommandError> {
        let mut running = self.running.lock().await;
        if running.installing() {
            return Err(CommandError::UpdateInstalling);
        }
        self.end_turn_in(&mut running).await;
        Ok(running)
    }
}
