//! Where a turn is written as it runs: its session, and the bus that tells
//! the HUD.

use std::sync::Arc;
use std::time::Instant;

use jarvis_protocol::{Event, LatencyStats, Millis, TokenUsage, TurnId, TurnStatus};
use parking_lot::Mutex;

use super::state::Shared;
use crate::events::EventBus;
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
}

impl TurnLog {
    /// Closes the turn in the session, records it and the engine's token
    /// counts (`usage`, for the telemetry), and publishes `turn.ended`.
    pub(super) async fn end(
        &self,
        status: TurnStatus,
        first_token_ms: Option<Millis>,
        error: Option<String>,
        usage: Option<TokenUsage>,
    ) {
        {
            // One lock for the first word, the end (which records), and
            // publishing `turn.ended`: a first word heard meanwhile is
            // either in this latency or recorded after it, `session_at` sees
            // both the ended turn and its `seq` or neither, and `turn.ended`
            // always precedes any `session.changed`.
            let mut shared = self.shared.lock();
            let latency = LatencyStats {
                first_token_ms,
                // Set by `tts.started`; a first word heard after the end is
                // added to the session's turn.
                first_word_ms: shared.first_word_ms(&self.turn_id),
                total_ms: self.elapsed_ms(),
            };
            shared.measured(&self.turn_id, usage);
            shared.end(&self.turn_id, status, latency);
            self.publish(Event::TurnEnded {
                status,
                latency,
                error,
            });
        }
        self.listen.on_turn_ended().await;
    }

    /// Adds `text` to the turn's answer and publishes it; the first one
    /// sets the turn's first token.
    pub(super) fn delta(&self, text: String, first_token_ms: &mut Option<Millis>) {
        // Appended and published under one lock: a reader of the session and
        // the bus's `seq` together (`Orchestrator::session_at`) sees both or
        // neither.
        let mut shared = self.shared.lock();
        if first_token_ms.is_none() {
            let elapsed = self.elapsed_ms();
            *first_token_ms = Some(elapsed);
            shared.first_token(elapsed);
        }
        shared.append(&self.turn_id, &text);
        self.publish(Event::TurnDelta { text });
    }

    pub(super) fn publish(&self, event: Event) {
        self.bus.publish(Some(self.turn_id.clone()), event);
    }

    /// The time since the turn started.
    fn elapsed_ms(&self) -> Millis {
        Millis::of(self.started.elapsed())
    }
}
