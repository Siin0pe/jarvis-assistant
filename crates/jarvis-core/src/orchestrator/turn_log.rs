//! Where a turn is written as it runs: its session, and the bus that tells
//! the HUD.

use std::sync::Arc;
use std::time::Instant;

use jarvis_protocol::{
    Event, HudView, LatencyStats, Millis, NoticeId, NoticeLevel, TokenUsage, ToolCall, ToolResult,
    TurnId, TurnStatus, VoiceLink,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::state::Shared;
use crate::events::{Delivery, EventBus};
use crate::listen::ListenController;

/// Where a turn is recorded: the session (which queues it for the store
/// when it ends) and the bus.
#[derive(Debug, Clone)]
pub(super) struct TurnLog {
    pub(super) bus: EventBus,
    pub(super) shared: Arc<Mutex<Shared>>,
    pub(super) turn_id: TurnId,
    pub(super) started: Instant,
    /// Told of the turn's end: the automatic pause counts again, and the
    /// follow-up window opens.
    pub(super) listen: Arc<ListenController>,
    /// Cancelled by a pause the model judged: nothing more of the turn is
    /// said (ADR-0245).
    pub(super) muted: CancellationToken,
}

impl TurnLog {
    /// Closes the turn in the session, records it and the engine's token
    /// counts (`usage`, for the telemetry), and publishes `turn.ended` once.
    ///
    /// Returns `true` when this call won the race to close the turn, or
    /// `false` when another caller (interruption, normal end or panic guard)
    /// already closed it (ADR-0241).
    pub(super) async fn end(
        &self,
        status: TurnStatus,
        error: Option<String>,
        usage: Option<TokenUsage>,
    ) -> bool {
        // An engine that broke its contract still has its turn closed.
        let status = if status.is_final() {
            status
        } else {
            tracing::error!(?status, "the engine ended the turn on no end");
            TurnStatus::Failed
        };
        let closed = {
            // One lock for « already closed? », the first token and first word,
            // the end (which records), and publishing `turn.ended`: only one
            // caller closes the turn, a first word heard meanwhile is either in
            // this latency or recorded after it, `session_at` sees both the
            // ended turn and its `seq` or neither, and `turn.ended` always
            // precedes the next `turn.started`.
            let mut shared = self.shared.lock();
            if shared.is_open(&self.turn_id) {
                let latency = LatencyStats {
                    first_token_ms: shared.first_token_ms(&self.turn_id),
                    // Set by `tts.started`; a first word heard after the end is
                    // added to the session's turn.
                    first_word_ms: shared.first_word_ms(&self.turn_id),
                    total_ms: self.elapsed_ms(),
                };
                shared.measured(&self.turn_id, usage);
                let ended = shared.end(&self.turn_id, status, latency);
                if ended {
                    // Before `turn.ended`: the draining task comes too late.
                    if let Some(id) = shared.wait_notice.take() {
                        self.publish(Event::NoticeClosed { id });
                    }
                    self.publish(Event::TurnEnded {
                        status,
                        latency,
                        error,
                    });
                }
                ended
            } else {
                false
            }
        };
        if closed {
            self.listen.on_turn_ended(&self.turn_id).await;
        }
        closed
    }

    /// Adds `text` to the turn's answer and publishes it while the turn is
    /// still open; the first one sets the turn's first token. Returns `false`
    /// when the turn has already closed.
    pub(super) fn delta(&self, text: String) -> bool {
        // Checked, appended and published under one lock: a closed turn writes
        // nothing more, and a reader of the session and the bus's `seq`
        // together (`Orchestrator::session_at`) sees both or neither.
        let mut shared = self.shared.lock();
        if !shared.is_open(&self.turn_id) {
            return false;
        }
        shared.first_token(&self.turn_id, self.elapsed_ms());
        shared.append(&self.turn_id, &text);
        self.publish(Event::TurnDelta { text });
        true
    }

    /// A pause the model judged, while this turn runs: the voice first
    /// (ADR-0245), then listening pauses. The turn goes on, shown only
    /// (ADR-0245). `stop_turn`, not `stop`: a sentence on its way to the
    /// voice, the first one included, stays unsaid.
    pub(super) async fn silence_and_pause(&self, voice: &dyn VoiceLink) {
        self.muted.cancel();
        self.shared.lock().question_cut();
        voice.stop_turn(self.turn_id.clone()).await;
        // The voice takes a stopped turn for an ended one: this one goes on,
        // and a « stop » heard while it does still ends it (ADR-0244).
        if self.is_open() {
            voice.turn_started(self.turn_id.clone()).await;
        }
        self.publish_if_open(Event::SpeechSentence { end: None });
        self.listen.pause().await;
    }

    /// Whether this turn is still open (not ended yet).
    pub(super) fn is_open(&self) -> bool {
        self.shared.lock().is_open(&self.turn_id)
    }

    /// Publishes `event` for this turn only while it is still open.
    pub(super) fn publish_if_open(&self, event: Event) -> bool {
        let shared = self.shared.lock();
        if !shared.is_open(&self.turn_id) {
            return false;
        }
        self.publish(event);
        true
    }

    /// Shows the notice of a wait while this turn is still open; the close
    /// of the turn closes it, unless [`close_wait`](Self::close_wait) did.
    pub(super) fn notify_wait(&self, text: String, delivery: Delivery) -> Option<NoticeId> {
        let mut shared = self.shared.lock();
        if !shared.is_open(&self.turn_id) {
            return None;
        }
        let id = self.bus.notify_turn(
            Some(self.turn_id.clone()),
            NoticeLevel::Info,
            text,
            delivery,
        );
        shared.wait_notice = Some(id.clone());
        Some(id)
    }

    /// Closes the wait notice `id`, unless the close of its turn did.
    pub(super) fn close_wait(&self, id: NoticeId) {
        let mut shared = self.shared.lock();
        if shared.wait_notice.as_ref() == Some(&id) {
            shared.wait_notice = None;
            self.publish(Event::NoticeClosed { id });
        }
    }

    /// Records `call` and publishes `tool.call` (and `ui.show` when `view` is
    /// set) atomically while this turn is still open.
    pub(super) fn record_call_and_publish(&self, call: ToolCall, view: Option<HudView>) -> bool {
        let mut shared = self.shared.lock();
        if !shared.is_open(&self.turn_id) {
            return false;
        }
        // Copies, here and below: the turn keeps what the event gives away.
        shared.record_call(&self.turn_id, call.clone());
        self.publish(Event::ToolCall { call });
        if let Some(view) = view {
            self.publish(Event::UiShow { view });
        }
        true
    }

    /// Records `result` and publishes `tool.result` atomically while this turn
    /// is still open.
    pub(super) fn record_result_and_publish(
        &self,
        result: ToolResult,
        duration_ms: Option<Millis>,
    ) -> bool {
        let mut shared = self.shared.lock();
        if !shared.is_open(&self.turn_id) {
            return false;
        }
        shared.record_result(&self.turn_id, result.clone());
        self.publish(Event::ToolResult {
            result,
            duration_ms,
        });
        true
    }

    pub(super) fn publish(&self, event: Event) {
        self.bus.publish(Some(self.turn_id.clone()), event);
    }

    /// The time since the turn started.
    fn elapsed_ms(&self) -> Millis {
        Millis::of(self.started.elapsed())
    }
}
