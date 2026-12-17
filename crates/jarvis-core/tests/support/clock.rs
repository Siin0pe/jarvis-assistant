//! The tests' clock: the fixed instant every time of a test comes from.
//! A leaf of the support, imported by the setup and the helpers.

use std::sync::atomic::{AtomicU64, Ordering};

use jarvis_core::Clock;

/// The time of the tests' clock: 2026-12-04, 09:30 in Paris.
pub(crate) const NOW_MS: u64 = 1_796_373_000_000;

/// A clock stopped at [`NOW_MS`].
#[derive(Debug)]
pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> jarvis_protocol::Timestamp {
        jarvis_protocol::Timestamp::new(NOW_MS)
    }
}

/// A clock at [`NOW_MS`] that the test moves by hand.
#[derive(Debug)]
pub(crate) struct ManualClock(AtomicU64);

impl ManualClock {
    pub(crate) fn new() -> Self {
        Self(AtomicU64::new(NOW_MS))
    }

    /// Moves the clock `ms` forward.
    pub(crate) fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> jarvis_protocol::Timestamp {
        jarvis_protocol::Timestamp::new(self.0.load(Ordering::SeqCst))
    }
}
