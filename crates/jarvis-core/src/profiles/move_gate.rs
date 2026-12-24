//! The model profiles' side of the models folder move (ADR-0128): a
//! `profile.select` during a move is refused, so no server starts on the
//! folder that is being copied.

use std::sync::Arc;

use crate::models_move::ModelsMoveGate;

use super::{Inner, ProfileManager};

impl ProfileManager {
    /// Gives the profiles the gate a models folder move holds: a
    /// `profile.select` during a move is refused (ADR-0128). Set once, at
    /// assembly.
    pub fn guard_moves(&self, gate: Arc<ModelsMoveGate>) {
        if self.inner.move_gate.set(gate).is_err() {
            tracing::warn!("the profiles already have a move gate");
        }
    }
}

impl Inner {
    /// Whether a models folder move holds the manager now.
    pub(super) fn moving(&self) -> bool {
        self.move_gate.get().is_some_and(|gate| gate.moving())
    }
}
