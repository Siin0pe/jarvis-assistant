//! Cutting what Jarvis is doing: the turn that runs, and the voice that
//! may still be sounding after it.

use std::sync::Arc;

use jarvis_protocol::{CommandError, TurnId, TurnStatus};
use tracing::Instrument;

use super::running::{Running, Slot};
use super::{Orchestrator, TURN_SPAN};

impl Orchestrator {
    /// Interrupts `turn_id` if it is the running turn (`turn.interrupt`),
    /// and returns once its `turn.ended` is published. A turn of this
    /// session already over is accepted and nothing happens.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownTurn`] when this session never had that turn.
    pub async fn interrupt(&self, turn_id: &TurnId) -> Result<(), CommandError> {
        let mut running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if &current.turn_id == turn_id)
            && let Some(current) = running.take_turn()
        {
            self.drop_judged(None);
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
    /// (`speech.stop`): the voice (§6.1, 100 ms), and a slow tool's
    /// sentence of the turn that was speaking, which stays unsaid. A card's
    /// question cut so was not heard whole (ADR-0251).
    pub async fn stop_speech(&self) {
        let hush = self.hush.lock().clone();
        self.cut_voice().await;
        hush.cancel();
    }

    /// Interrupts whatever turn runs (barge-in, « stop », a profile
    /// switch). With no turn running, still stops the voice: the end of an
    /// answer may still be playing.
    pub(super) async fn interrupt_current(&self) {
        let mut running = self.running.lock().await;
        self.end_turn_in(&mut running).await;
    }

    /// « stop », its speech ended at `said_at_ms`: interrupts the turn said
    /// over, as [`interrupt_current`](Self::interrupt_current)
    /// does. A turn asked for after it answers a later request, typed or
    /// said, and goes on: its transcript can come once that turn runs (the
    /// end of the utterance, a short word read again). The user leaves what
    /// a plugin waited for, unless the turn goes on.
    ///
    /// The sentences up to `upto` still with the judge are dropped, all of
    /// them when `None`. `false` when a later turn goes on: the stop did
    /// nothing.
    pub(super) async fn interrupt_said(
        &self,
        said_at_ms: jarvis_protocol::Timestamp,
        upto: Option<u64>,
    ) -> bool {
        let mut running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if current.asked_at_ms > said_at_ms) {
            tracing::debug!("stop said ahead of the running turn, the turn goes on");
            return false;
        }
        self.drop_judged(upto);
        self.end_turn_in(&mut running).await;
        // After the turn's end: what it declared is forgotten too.
        self.forget_awaited();
        true
    }

    /// A pause the short intent request judged, its speech ended at
    /// `said_at_ms`, numbered `order`: Jarvis falls silent, then listening
    /// pauses. The turn it is said over goes on in writing, so an action under
    /// way is not cut (ADR-0245). As a stop, nothing happens over a turn asked
    /// for later, the sentences up to `order` are dropped, and the user
    /// leaves what a plugin waited for.
    pub(super) async fn pause_said(&self, said_at_ms: jarvis_protocol::Timestamp, order: u64) {
        let running = self.running.lock().await;
        if matches!(&*running, Slot::Turn(current) if current.asked_at_ms > said_at_ms) {
            tracing::debug!("pause said ahead of the running turn, ignored");
            return;
        }
        self.drop_judged(Some(order));
        if let Some(current) = running.live_turn() {
            current.log.silence_and_pause(&*self.voice).await;
        } else {
            // The end of an answer may still be playing.
            self.cut_voice().await;
            self.listen.pause().await;
        }
        self.forget_awaited();
    }

    /// `voice.stop_heard`: a stop begun at `speech_start_ms`, Jarvis silent
    /// while `turn_id` ran, cuts it as by hand, ahead of its transcript
    /// (ADR-0244). Nothing happens once that turn ended or was replaced, when
    /// it started after the speech, or while a card waits: the transcript
    /// decides there.
    pub(super) async fn interrupt_heard(
        &self,
        turn_id: &TurnId,
        speech_start_ms: jarvis_protocol::Timestamp,
    ) {
        let mut running = self.running.lock().await;
        let meant = running.live_turn().is_some_and(|current| {
            &current.turn_id == turn_id && current.started_at_ms <= speech_start_ms
        });
        // Not `open_card`, which takes the running lock held here.
        if !meant || !self.cards.pending().is_empty() {
            tracing::debug!("stop heard over no turn it can end");
            return;
        }
        // Before the turn's end, which would take Jarvis back to rest and
        // drop the transcript still to come.
        self.drop_judged(None);
        self.listen.on_stop_heard().await;
        self.end_turn_in(&mut running).await;
    }

    /// Jarvis was stopped: the sentences up to `upto`, or all those the
    /// judge still has, start nothing. Ordered as they came, never by the
    /// clock, which can step back. A barge-in does not count: a cough would
    /// lose the sentence in silence.
    pub(super) fn drop_judged(&self, upto: Option<u64>) {
        let mut shared = self.shared.lock();
        let upto = upto.unwrap_or(shared.transcripts);
        shared.stopped_upto = shared.stopped_upto.max(upto);
    }

    /// Ends the turn in `slot`, or stops the voice when it holds none.
    pub(super) async fn end_turn_in(&self, slot: &mut Slot) {
        match slot.take_turn() {
            Some(current) => self.stop(current).await,
            None => self.voice.stop().await,
        }
    }

    /// Cancels a turn, closes its open card, stops the voice, closes the turn
    /// itself under the session lock, and lets the old task drain in the
    /// background (ADR-0241).
    ///
    /// The voice is stopped once (`VoiceLink::stop_turn`), keeping `turn_id`
    /// silent until the draining task ends and calls `release_turn`: a late first
    /// sentence is dropped without a second `voice.stop()` that would cut the
    /// next turn's answer.
    pub(super) async fn stop(&self, running: Running) {
        let Running {
            turn_id,
            cancel,
            log,
            task,
            ..
        } = running;
        cancel.disarm().cancel();
        self.cards.close_turn(&turn_id);
        // Said under an id of its own, which the voice keeps silent too: the
        // draining task may only now be handing it over.
        let question = self.shared.lock().said.drop_question_of(&turn_id);
        if task.is_finished() {
            // No task runs any more, so no late sentence can arrive; still cut
            // an answer whose last sentence may still be playing.
            self.voice.stop().await;
            log.end(TurnStatus::Interrupted, None, None).await;
            if let Err(err) = task.await {
                tracing::warn!(turn_id = %turn_id.as_str(), error = %err, "turn task failed");
            }
        } else {
            self.voice.stop_turn(turn_id.clone()).await;
            if let Some(question) = &question {
                self.voice.stop_turn(question.clone()).await;
            }
            log.end(TurnStatus::Interrupted, None, None).await;
            let voice = Arc::clone(&self.voice);
            let span = tracing::error_span!(TURN_SPAN, turn_id = %turn_id.as_str());
            self.draining.spawn(
                async move {
                    if let Err(err) = task.await {
                        tracing::warn!(error = %err, "turn task failed");
                    }
                    if let Some(question) = question {
                        voice.release_turn(question).await;
                    }
                    voice.release_turn(turn_id).await;
                }
                .instrument(span),
            );
        }
    }

    /// Waits for every interrupted turn task still draining to finish.
    /// Serialized on `drain_wait` so concurrent callers cannot reopen the
    /// tracker while another caller awaits it.
    pub(super) async fn wait_draining(&self) {
        let _one = self.drain_wait.lock().await;
        self.draining.close();
        self.draining.wait().await;
        self.draining.reopen();
    }
}
