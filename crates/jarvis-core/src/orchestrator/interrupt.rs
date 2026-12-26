//! Cutting what Jarvis is doing: the turn that runs, and the voice that
//! may still be sounding after it.

use jarvis_protocol::{CommandError, TurnId};

use super::Orchestrator;
use super::running::{Running, Slot};

impl Orchestrator {
    /// Interrupts `turn_id` if it is the running turn (`turn.interrupt`),
    /// and returns once its `turn.ended` is published. A turn of this
    /// session already over is accepted and nothing happens.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownTurn`] when this session never had that turn.
    pub async fn interrupt(&self, turn_id: &TurnId) -> Result<(), CommandError> {
        // Cut by hand: what the user says next is a request of its own.
        self.close_request();
        let mut running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if &current.turn_id == turn_id)
            && let Some(current) = running.take_turn()
        {
            self.stop(current).await;
            return Ok(());
        }
        if self.shared.lock().knows(turn_id) {
            // An install's mark took the ended turn's place: the end of its
            // answer may still be playing.
            if matches!(*running, Slot::Installing(_)) {
                self.voice.stop().await;
            }
            Ok(())
        } else {
            Err(CommandError::UnknownTurn {
                turn_id: turn_id.clone(),
            })
        }
    }

    /// The user left what a plugin waited for (`Shared::forget_awaited`).
    pub(super) fn forget_awaited(&self) {
        self.shared.lock().forget_awaited();
    }

    /// Silences the current answer without stopping the turn
    /// (`speech.stop`): the voice (§6.1, 100 ms), and the spoken wait
    /// announcement of the turn that was speaking, which stays unsaid. A
    /// card's question cut so was not heard whole (ADR-0106).
    pub async fn stop_speech(&self) {
        let hush = self.hush.lock().clone();
        self.cut_voice().await;
        hush.cancel();
    }

    /// Interrupts whatever turn runs (barge-in, « stop », a profile
    /// switch). With no turn running, still stops the voice: the end of an
    /// answer may still be playing.
    pub(super) async fn interrupt_current(&self) {
        drop(self.interrupt_held().await);
    }

    /// « stop », its speech ended at `said_at_ms`: interrupts the turn said
    /// over, as [`interrupt_current`](Self::interrupt_current)
    /// does. A turn that started after it answers a later request, typed or
    /// said, and goes on: its transcript can come once that turn runs (the
    /// end of the utterance, a short word read again). The user leaves what
    /// a plugin waited for, unless the turn goes on.
    pub(super) async fn interrupt_said(&self, said_at_ms: jarvis_protocol::Timestamp) {
        let mut running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if current.started_at_ms > said_at_ms) {
            tracing::debug!("stop said ahead of the running turn, the turn goes on");
            return;
        }
        self.end_turn_in(&mut running).await;
        // After the turn's end: what it declared is forgotten too.
        self.forget_awaited();
    }

    /// Interrupts whatever turn runs, as [`interrupt_current`](Self::interrupt_current)
    /// does, and keeps the running lock: no turn starts until the caller,
    /// which changes the session, drops it.
    pub(super) async fn interrupt_held(&self) -> tokio::sync::MutexGuard<'_, Slot> {
        let mut running = self.running.lock().await;
        self.end_turn_in(&mut running).await;
        running
    }

    /// Ends the turn in `slot`, or stops the voice when it holds none.
    pub(super) async fn end_turn_in(&self, slot: &mut Slot) {
        match slot.take_turn() {
            Some(current) => self.stop(current).await,
            None => self.voice.stop().await,
        }
    }

    /// Cancels a turn, stops the voice, and waits for the turn's end.
    ///
    /// The voice is stopped at once (speech stops within 100 ms, spec
    /// §6.1), and once more when the turn has ended: a sentence handed over
    /// just as the token was cancelled is cut too.
    pub(super) async fn stop(&self, running: Running) {
        let Running {
            turn_id,
            cancel,
            task,
            ..
        } = running;
        cancel.disarm().cancel();
        self.voice.stop().await;
        if let Err(err) = task.await {
            tracing::warn!(turn_id = %turn_id.as_str(), error = %err, "turn task failed");
        }
        self.voice.stop().await;
    }
}
