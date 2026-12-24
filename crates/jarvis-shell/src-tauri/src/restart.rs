//! A clean restart requested by a change that applies at the next start, such
//! as the models folder chosen on a first launch (ADR-0129): the exit is
//! requested now, and the process is relaunched after `run_return`, once the
//! core has stopped and the last log lines are written.

use std::sync::atomic::{AtomicBool, Ordering};

/// Set when a restart was asked; `false` otherwise.
static REQUESTED: AtomicBool = AtomicBool::new(false);

/// Asks for a restart at the end of this run.
pub(crate) fn request() {
    REQUESTED.store(true, Ordering::SeqCst);
}

/// Whether a restart was asked, clearing it.
pub(crate) fn requested() -> bool {
    REQUESTED.swap(false, Ordering::SeqCst)
}
