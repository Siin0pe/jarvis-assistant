//! The pace of the first engine: the least time between two of its requests.

use std::time::Duration;

use parking_lot::Mutex;
use tokio::time::Instant;

/// The least time between two requests to the first engine, shared by every
/// search of the plugin: each request takes the next free slot.
#[derive(Debug)]
pub(crate) struct Pace {
    interval: Duration,
    /// The first instant the next request may leave; `None` before the first.
    next: Mutex<Option<Instant>>,
}

impl Pace {
    pub(crate) fn new(interval: Duration) -> Self {
        Self {
            interval,
            next: Mutex::new(None),
        }
    }

    /// The instant a request may leave, taken when it is no later than
    /// `limit`; `None`, and nothing taken, when the next free slot is later.
    pub(crate) fn take_before(&self, limit: Instant) -> Option<Instant> {
        let now = Instant::now();
        let mut next = self.next.lock();
        let slot = next.map_or(now, |free| free.max(now));
        if slot > limit {
            return None;
        }
        *next = Some(slot + self.interval);
        Some(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn two_immediate_slots_are_spaced_by_the_interval() {
        let interval = Duration::from_secs(2);
        let pace = Pace::new(interval);
        let deadline = Instant::now() + Duration::from_secs(10);
        let first = pace.take_before(deadline).expect("first slot fits");
        let second = pace.take_before(deadline).expect("second slot fits");
        assert_eq!(second.duration_since(first), interval);
    }
}
