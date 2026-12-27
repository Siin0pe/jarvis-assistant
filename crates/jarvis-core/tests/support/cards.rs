//! A double of the orchestrator's validation cards (`Cards`), for its test
//! files: included by `orchestrator.rs`, which re-exports it.

use jarvis_core::{Cards, SpokenAnswer};
use jarvis_protocol::{PermissionRequest, PlanId, TurnId, UserDecision};
use parking_lot::Mutex;

/// Validation cards a test opens for a turn; records each decision.
#[derive(Default)]
pub(crate) struct FakeCards {
    open: Mutex<Option<TurnId>>,
    decided: Mutex<Vec<(TurnId, UserDecision)>>,
    /// The plans said aloud that the last spoken answer came with.
    pub(crate) heard: Mutex<Vec<PlanId>>,
    /// What `pending` gives.
    pub(crate) pending: Mutex<Vec<PermissionRequest>>,
}

impl FakeCards {
    /// Opens a card for `turn_id`.
    pub(crate) fn open(&self, turn_id: TurnId) {
        *self.open.lock() = Some(turn_id);
    }

    /// The decisions made, in order.
    pub(crate) fn decided(&self) -> Vec<(TurnId, UserDecision)> {
        self.decided.lock().clone()
    }
}

impl Cards for FakeCards {
    fn decide_open(
        &self,
        turn_id: &TurnId,
        decision: UserDecision,
        heard: &[PlanId],
    ) -> SpokenAnswer {
        heard.clone_into(&mut self.heard.lock());
        let mut open = self.open.lock();
        if open.as_ref() != Some(turn_id) {
            return SpokenAnswer::NoCard;
        }
        *open = None;
        self.decided.lock().push((turn_id.clone(), decision));
        SpokenAnswer::Decided
    }

    fn pending(&self) -> Vec<PermissionRequest> {
        self.pending.lock().clone()
    }

    fn close_turn(&self, turn_id: &TurnId) {
        let mut open = self.open.lock();
        if open.as_ref() == Some(turn_id) {
            *open = None;
        }
    }
}
