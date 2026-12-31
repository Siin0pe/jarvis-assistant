//! Lines under the clock, as the core publishes them (JAR-824).

use crate::event::{Event, EventEnvelope};
use crate::home::{HomeEntry, HomeOpen};
use crate::ids::PluginId;
use crate::model::ModelHealth;
use crate::tool::Localized;
use crate::units::Timestamp;

use super::script::Script;

/// The reminder's time: 1 December 2026 at 10:30 in Paris, the day of the
/// demo's clock.
const AT_MS: u64 = 1_796_117_400_000;

/// The reading's time: 1 December 2026 at 9:00 in Paris, the day of the
/// demo's clock.
const READ_AT_MS: u64 = 1_796_112_000_000;

/// An hour, in milliseconds.
const HOUR_MS: u64 = 60 * 60 * 1_000;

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
            Event::HomeChanged {
                lines: vec![HomeEntry {
                    source: PluginId::new("jarvis.reminders"),
                    lead: Some(Localized::en_fr("10:30", "10:30")),
                    text: Localized::en_fr("Call Alex for dinner", "Appeler Alex pour le dîner"),
                    until_ms: Some(Timestamp::new(AT_MS)),
                    open: Some(HomeOpen::Window),
                }],
            },
        )
        .done()
}

/// A core at rest with a fresh reading of the weather.
#[must_use]
pub fn weather_reading() -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            0,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            0,
            Event::HomeChanged {
                lines: vec![HomeEntry {
                    source: PluginId::new("jarvis.weather"),
                    lead: Some(Localized::en_fr("09:00", "09:00")),
                    text: Localized::en_fr(
                        "4 °C, partly cloudy · Lyon, Auvergne-Rhône-Alpes, France",
                        "4 °C, partiellement nuageux · Lyon, Auvergne-Rhône-Alpes, France",
                    ),
                    until_ms: Some(Timestamp::new(READ_AT_MS + HOUR_MS)),
                    open: Some(HomeOpen::Credit),
                }],
            },
        )
        .done()
}
