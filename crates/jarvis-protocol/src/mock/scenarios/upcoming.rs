//! A reminder to come, as the core publishes it under the clock (JAR-543).

use crate::event::{Event, EventEnvelope};
use crate::model::ModelHealth;
use crate::units::Timestamp;
use crate::upcoming::UpcomingItem;

use super::script::Script;

/// The reminder's time: 1 December 2026 at 10:30 in Paris, the day of the
/// demo's clock.
const AT_MS: u64 = 1_796_117_400_000;

/// A core at rest with a reminder to come.
#[must_use]
pub fn upcoming_reminder() -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            0,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            0,
            Event::UpcomingChanged {
                next: Some(UpcomingItem {
                    at_ms: Timestamp::new(AT_MS),
                    title: "Appeler Alex pour le dîner".to_owned(),
                }),
            },
        )
        .done()
}
