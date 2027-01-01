//! The place of the running turn, as the orchestrator and its command
//! modules see it: free, a turn's, or an install's.

use jarvis_protocol::TurnId;
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::turn_log::TurnLog;

/// The running turn. Dropped without `Orchestrator::stop` (the orchestrator
/// dropped, a panic), its guard still cancels the turn, which then ends with
/// `Done { Interrupted }`.
#[derive(Debug)]
pub(super) struct Running {
    pub(super) turn_id: TurnId,
    /// When it started, on the core's clock: a « stop » whose speech ends
    /// earlier is for an earlier turn.
    pub(super) started_at_ms: jarvis_protocol::Timestamp,
    /// When it was asked for: the end of the speech of a spoken request,
    /// else its start. What was said before it is about an earlier turn.
    pub(super) asked_at_ms: jarvis_protocol::Timestamp,
    pub(super) cancel: DropGuard,
    /// Closes the turn under the session lock when the core interrupts it
    /// without waiting for `task` (ADR-0165).
    pub(super) log: TurnLog,
    pub(super) task: JoinHandle<()>,
}

impl Running {
    /// Its task has not ended yet.
    pub(super) fn is_live(&self) -> bool {
        !self.task.is_finished()
    }
}

/// Who holds the place of the running turn. One turn runs at a time, and an
/// install runs between two turns: a path that starts a turn handles both.
#[derive(Debug, Default)]
pub(super) enum Slot {
    /// No turn since the start, or since the last one was interrupted.
    #[default]
    Free,
    /// The last turn started, which may have ended since.
    Turn(Running),
    /// An install runs while its token is not cancelled.
    Installing(CancellationToken),
}

impl Slot {
    /// The turn running now, its task not ended yet.
    pub(super) fn live_turn(&self) -> Option<&Running> {
        match self {
            Self::Turn(running) if running.is_live() => Some(running),
            Self::Turn(_) | Self::Free | Self::Installing(_) => None,
        }
    }

    /// Takes the last turn out, ended or not. An install's mark stays: no
    /// interrupt ends an install.
    pub(super) fn take_turn(&mut self) -> Option<Running> {
        match std::mem::take(self) {
            Self::Turn(running) => Some(running),
            other @ (Self::Free | Self::Installing(_)) => {
                *self = other;
                None
            }
        }
    }

    /// Whether an install holds the place now.
    pub(super) fn installing(&self) -> bool {
        matches!(self, Self::Installing(mark) if !mark.is_cancelled())
    }

    /// Marks an install, `None` while a turn runs or another install does.
    /// The mark lasts until the guard is dropped, which takes no lock.
    pub(super) fn install(&mut self) -> Option<DropGuard> {
        if self.live_turn().is_some() || self.installing() {
            return None;
        }
        let mark = CancellationToken::new();
        *self = Self::Installing(mark.clone());
        Some(mark.drop_guard())
    }
}
