//! The gate a models folder move holds: while it moves, downloads, profile
//! switches and a recognition change are refused (ADR-0128).

use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_protocol::CommandError;

/// Why a change is refused while the models move, for the log and the HUD.
pub(crate) const MOVING_REASON: &str = "the models folder is being moved";

/// The one move gate shared by the installer, the profiles and the
/// settings. One move holds it from pausing the installer to its end; a
/// second move is refused while it is held.
#[derive(Debug, Default)]
pub struct ModelsMoveGate(AtomicBool);

impl ModelsMoveGate {
    /// A gate no move holds.
    #[must_use]
    pub fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    /// Whether a models folder move is under way.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// Takes the gate for a move; `false` when one is already under way.
    #[must_use]
    pub fn begin(&self) -> bool {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Releases the gate once the move ended (cancelled, failed or done).
    pub fn end(&self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The refusal of a change during a move.
pub(crate) fn moving_error() -> CommandError {
    CommandError::InvalidArgument {
        reason: MOVING_REASON.to_owned(),
    }
}
