//! The profile change the model asked for while its answer runs:
//! one target, the last asked, applied by one waiting task.

use jarvis_protocol::{ModelProfileId, TurnId};

/// The pending change. Asking for the profile in use again cancels it.
#[derive(Debug, Default)]
pub(super) struct PendingSwitch {
    /// The profile asked for, or `None` when the change was cancelled.
    target: Option<ModelProfileId>,
    /// The turn that made the last request.
    asked_in: Option<TurnId>,
    /// Whether that turn ended otherwise than `done`, noted as a change of
    /// conversation takes it out of the session.
    unanswered: bool,
    /// Bumped at each request, so the waiting task knows a later one replaced
    /// the one it read.
    revision: u64,
    /// Whether a task waits for the answer, or runs the switch.
    waiting: bool,
}

/// What [`PendingSwitch::ask`] answered, and so what to tell the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// A switch to the profile asked for will happen once the answer ends;
    /// `start_waiting` when no task waits for it yet, so one must start.
    Switching { start_waiting: bool },
    /// The profile in use was asked for: no change is pending any more.
    Staying,
}

impl PendingSwitch {
    /// Records the request of `profile`, made in `turn` while `active` is in
    /// use; says what to answer, and whether a task must start waiting.
    pub(super) fn ask(
        &mut self,
        turn: &TurnId,
        active: &ModelProfileId,
        profile: &ModelProfileId,
    ) -> Asked {
        self.revision = self.revision.wrapping_add(1);
        // Copies: kept until the switch, the caller keeps its own.
        self.asked_in = Some(turn.clone());
        self.unanswered = false;
        if profile == active {
            self.target = None;
            return Asked::Staying;
        }
        self.target = Some(profile.clone());
        let start_waiting = !self.waiting;
        self.waiting = true;
        Asked::Switching { start_waiting }
    }

    /// The turn that made the last request.
    pub(super) fn asked_in(&self) -> Option<&TurnId> {
        self.asked_in.as_ref()
    }

    /// Records that the turn of the last request did not end `done`.
    pub(super) fn mark_unanswered(&mut self) {
        self.unanswered = true;
    }

    /// Whether [`mark_unanswered`](Self::mark_unanswered) was called since
    /// the last request.
    pub(super) fn is_unanswered(&self) -> bool {
        self.unanswered
    }

    /// The target to apply now, with the revision it was read at.
    pub(super) fn target(&self) -> (Option<ModelProfileId>, u64) {
        (self.target.clone(), self.revision)
    }

    /// Ends the change if no later request replaced revision `seen`; `false`
    /// when one did, so the waiting task applies it.
    pub(super) fn finish(&mut self, seen: u64) -> bool {
        let latest = self.revision == seen;
        if latest {
            self.cancel();
        }
        latest
    }

    /// Gives the change up if the last request was made in `turn`, whose
    /// answer did not end; `false` when it was made in another.
    pub(super) fn abandon(&mut self, turn: &TurnId) -> bool {
        let asked_there = self.asked_in.as_ref() == Some(turn);
        if asked_there {
            self.cancel();
        }
        asked_there
    }

    /// Forgets the change: no task waits any more.
    pub(super) fn cancel(&mut self) {
        self.target = None;
        self.asked_in = None;
        self.waiting = false;
    }
}
