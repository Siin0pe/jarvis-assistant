//! The wall clock of the application, for the core (JAR-62).

use std::time::{SystemTime, UNIX_EPOCH};

use jarvis_core::Clock;

/// The system's wall clock, for the core (JAR-61).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    /// A clock set before 1970 reads as the epoch.
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_clock_reads_the_wall_clock() {
        // 2026-01-01 in milliseconds: the clock of any machine running this.
        assert!(SystemClock.now_ms() > 1_767_225_600_000);
    }
}
