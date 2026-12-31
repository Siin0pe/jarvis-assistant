//! The orchestrator as the update sees the turns: an install runs
//! between two turns, never during one, and what it holds back.

use async_trait::async_trait;
use futures::future::BoxFuture;
use jarvis_protocol::{CommandError, TurnId};

use super::Orchestrator;
use super::ports::BetweenAnswers;
use super::running::Slot;
use crate::update::Turns;

#[async_trait]
impl Turns for Orchestrator {
    /// Marks the place of the running turn while `work` runs: a request
    /// made meanwhile is refused, and an interrupt answers at once. The lock
    /// is held from the check to the mark only; any interrupted turn still
    /// draining finishes before `work` runs (ADR-0165).
    async fn between_turns(&self, work: BoxFuture<'_, ()>) -> bool {
        let mark = self.running.lock().await.install();
        let Some(_installing) = mark else {
            return false;
        };
        self.wait_draining().await;
        work.await;
        true
    }
}

#[async_trait]
impl BetweenAnswers for Orchestrator {
    async fn between_answers(&self, ended: Option<TurnId>, restart: Box<dyn FnOnce() + Send>) {
        // A request being started holds the lock until its turn is in place.
        let running = self.running.lock().await;
        let answering = running
            .live_turn()
            .is_some_and(|turn| Some(&turn.turn_id) != ended.as_ref());
        if !answering {
            restart();
        }
    }
}

impl Orchestrator {
    /// Ends the turn and keeps the running lock, for a change an update
    /// being installed refuses (the conversation, the model): checked before
    /// anything is cut, under the lock the change keeps, and waits for any
    /// draining turn task to finish before the change applies (ADR-0165).
    pub(super) async fn interrupt_for_change(
        &self,
    ) -> Result<tokio::sync::MutexGuard<'_, Slot>, CommandError> {
        let mut running = self.running.lock().await;
        if running.installing() {
            return Err(CommandError::UpdateInstalling);
        }
        self.drop_judged(None);
        self.end_turn_in(&mut running).await;
        self.wait_draining().await;
        Ok(running)
    }
}
