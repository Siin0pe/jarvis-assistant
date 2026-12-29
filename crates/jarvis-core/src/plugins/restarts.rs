//! When a plugin that crashed is started again, and when it is given up
//! (spec §6.4: three restarts, then disabled with a notice).

use std::time::Duration;

use tokio::time::Instant;

/// Restarts of a plugin that crashes before it is given up (spec §6.4).
pub(crate) const RESTARTS: u8 = 3;

/// The longest a plugin's start may take, its servers' initialization and
/// tool lists included; past it, the start counts as a crash. Proposed:
/// the 30 s a tool call gets (§6.2).
pub const PLUGIN_START_LIMIT: Duration = Duration::from_secs(30);

/// Running this long without a crash forgets the earlier ones. Proposed:
/// the model server's own rule (ADR-0013).
pub(crate) const CALM: Duration = Duration::from_mins(10);

/// The crashes of one plugin since it last ran [`CALM`] long.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Restarts {
    attempts: u8,
    /// When the plugin last started and answered.
    running_since: Option<Instant>,
}

/// What to do after a crash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AfterCrash {
    /// Start it again: restart `attempt` of [`RESTARTS`].
    Restart(u8),
    /// Leave it stopped, and tell the user.
    GiveUp,
}

impl Restarts {
    /// The plugin started and answered at `now`.
    pub(crate) fn started(&mut self, now: Instant) {
        self.running_since = Some(now);
    }

    /// The plugin crashed, or failed to start, at `now`.
    pub(crate) fn crashed(&mut self, now: Instant) -> AfterCrash {
        let calm = self
            .running_since
            .take()
            .is_some_and(|since| now.duration_since(since) >= CALM);
        if calm {
            self.attempts = 0;
        }
        if self.attempts < RESTARTS {
            self.attempts += 1;
            AfterCrash::Restart(self.attempts)
        } else {
            AfterCrash::GiveUp
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AfterCrash, CALM, Duration, Instant, RESTARTS, Restarts};

    #[test]
    fn three_restarts_then_gives_up() {
        let now = Instant::now();
        let mut restarts = Restarts::default();
        restarts.started(now);
        assert_eq!(restarts.crashed(now), AfterCrash::Restart(1));
        // A start that fails counts too.
        assert_eq!(restarts.crashed(now), AfterCrash::Restart(2));
        restarts.started(now);
        assert_eq!(restarts.crashed(now + CALM / 2), AfterCrash::Restart(3));
        restarts.started(now + CALM / 2);
        assert_eq!(restarts.crashed(now + CALM), AfterCrash::GiveUp);
    }

    #[test]
    fn once_given_up_every_later_crash_gives_up_too() {
        let now = Instant::now();
        let mut restarts = Restarts::default();
        for attempt in 1..=RESTARTS {
            assert_eq!(restarts.crashed(now), AfterCrash::Restart(attempt));
        }
        assert_eq!(restarts.crashed(now), AfterCrash::GiveUp);
        assert_eq!(restarts.crashed(now), AfterCrash::GiveUp);
    }

    #[test]
    fn running_calm_long_forgets_the_crashes() {
        let now = Instant::now();
        let mut restarts = Restarts::default();
        restarts.started(now);
        assert_eq!(restarts.crashed(now), AfterCrash::Restart(1));
        restarts.started(now);
        assert_eq!(restarts.crashed(now), AfterCrash::Restart(2));
        restarts.started(now);
        // Just short of calm: still counted.
        let almost = now + CALM - Duration::from_millis(1);
        assert_eq!(restarts.crashed(almost), AfterCrash::Restart(3));
        restarts.started(almost);
        assert_eq!(restarts.crashed(almost + CALM), AfterCrash::Restart(1));
    }
}
