//! Builds the scripted streams: envelopes with increasing `seq` and `tsMs`.

use crate::event::{Event, EventEnvelope};
use crate::ids::TurnId;
use crate::tool::ToolContent;

/// Builds envelopes with increasing `seq` and `tsMs`.
pub(super) struct Script {
    seq: u64,
    ts_ms: u64,
    turn: Option<TurnId>,
    events: Vec<EventEnvelope>,
}

impl Script {
    pub(super) fn new(turn: Option<&str>) -> Self {
        Self {
            seq: 0,
            ts_ms: 10_000,
            turn: turn.map(TurnId::new),
            events: Vec::new(),
        }
    }

    pub(super) fn after(mut self, ms: u64, event: Event) -> Self {
        self.seq += 1;
        self.ts_ms += ms;
        self.events.push(EventEnvelope {
            seq: self.seq,
            ts_ms: self.ts_ms,
            turn_id: self.turn.clone(),
            event,
        });
        self
    }

    /// An event outside any turn (health, levels), while the following
    /// ones still belong to the current turn: the core stamps no turn on
    /// them.
    pub(super) fn global(mut self, ms: u64, event: Event) -> Self {
        let turn = self.turn.take();
        self = self.after(ms, event);
        self.turn = turn;
        self
    }

    /// Following events belong to another turn.
    pub(super) fn turn(mut self, turn: &str) -> Self {
        self.turn = Some(TurnId::new(turn));
        self
    }

    pub(super) fn done(self) -> Vec<EventEnvelope> {
        self.events
    }
}

pub(super) fn text(text: &str) -> Vec<ToolContent> {
    vec![ToolContent::Text { text: text.into() }]
}
