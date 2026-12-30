//! The wall clock of the application, for the core.

use std::time::{SystemTime, UNIX_EPOCH};

use jarvis_core::Clock;

/// The system's wall clock, for the core.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    /// A clock set before 1970 reads as the epoch.
    fn now(&self) -> jarvis_protocol::Timestamp {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(jarvis_protocol::Timestamp::new(0), |since| {
                jarvis_protocol::Timestamp::new(jarvis_protocol::Millis::of(since).get())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, SystemClock};

    #[test]
    fn the_system_clock_reads_the_wall_clock() {
        // 2026-01-01 in milliseconds: the clock of any machine running this.
        assert!(SystemClock.now() > jarvis_protocol::Timestamp::new(1_767_225_600_000));
    }
}
