//! The profile change the model asked for while its answer runs (JAR-208):
//! one target, the last asked, applied once by one waiting task.

use jarvis_protocol::ModelProfileId;

/// The profile change the model asked for while its answer runs (JAR-208):
/// one target, the last asked, applied by one waiting task. Asking for the
/// profile in use again cancels it.
#[derive(Debug, Default)]
pub(super) struct PendingSwitch {
    /// The profile asked for, or `None` when the change was cancelled.
    target: Option<ModelProfileId>,
    /// Bumped at each request that changes the target, so the one waiting
    /// task knows a later request replaced the one it read.
    revision: u64,
    /// Whether a task waits for the answer, or runs the switch.
    waiting: bool,
}

/// What [`PendingSwitch::ask`] answered, and so what to tell the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// A switch to the profile asked for will happen once the answer ends.
    Switching,
    /// The profile in use was asked for: the pending change is cancelled.
    Staying,
}

impl PendingSwitch {
    /// Records the request of `profile` while `active` is in use, and says
    /// what to answer and whether a task must start waiting.
    pub(super) fn ask(
        &mut self,
        active: &ModelProfileId,
        profile: &ModelProfileId,
    ) -> (Asked, bool) {
        self.revision = self.revision.wrapping_add(1);
        if profile == active {
            // Asking for the profile in use again cancels the change.
            self.target = None;
            return (Asked::Staying, false);
        }
        self.target = Some(profile.clone());
        let start = !self.waiting;
        self.waiting = true;
        (Asked::Switching, start)
    }

    /// The target to apply now, with the revision it was read at.
    pub(super) fn target(&self) -> (Option<ModelProfileId>, u64) {
        (self.target.clone(), self.revision)
    }

    /// Ends the change if no later request replaced revision `seen`; `false`
    /// when one did, so the waiting task applies it.
    pub(super) fn finish(&mut self, seen: u64) -> bool {
        if self.revision != seen {
            return false;
        }
        self.target = None;
        self.waiting = false;
        true
    }

    /// Gives the change up: the answer did not end, so the profile stays.
    pub(super) fn cancel(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.target = None;
        self.waiting = false;
    }
}
