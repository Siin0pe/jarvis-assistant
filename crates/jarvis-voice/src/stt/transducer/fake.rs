//! Test fakes of the transducer's outside: a thread priority that counts.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::priority::{Priority, PriorityError, Raised, ThreadPriority};

/// Counts the threads it raised.
#[derive(Debug, Default)]
pub(super) struct CountingPriority(AtomicUsize);

impl CountingPriority {
    pub(super) fn raised(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl ThreadPriority for CountingPriority {
    fn raise_current(&self) -> Result<Raised, PriorityError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Raised {
            before: Priority::Nice(0),
            after: Priority::Nice(-10),
        })
    }

    fn current(&self) -> Result<Priority, PriorityError> {
        Ok(Priority::Nice(0))
    }
}
