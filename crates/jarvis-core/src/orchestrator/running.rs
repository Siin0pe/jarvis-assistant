//! The running turn, as the orchestrator and its command modules see it.

use jarvis_protocol::TurnId;
use tokio::task::JoinHandle;
use tokio_util::sync::DropGuard;

/// The running turn. Dropped without `Orchestrator::stop` (the orchestrator
/// dropped, a panic), its guard still cancels the turn, which then ends with
/// `Done { Interrupted }`.
#[derive(Debug)]
pub(super) struct Running {
    pub(super) turn_id: TurnId,
    pub(super) cancel: DropGuard,
    pub(super) task: JoinHandle<()>,
}

impl Running {
    /// Its task has not ended yet.
    pub(super) fn is_live(&self) -> bool {
        !self.task.is_finished()
    }
}
