//! A reading of the weather, as the core publishes it under the clock
//! (JAR-542).

use crate::event::{Event, EventEnvelope};
use crate::model::ModelHealth;
use crate::units::Timestamp;
use crate::weather::{Sky, WeatherReading};

use super::script::Script;

/// The reading's time: 1 December 2026 at 9:00 in Paris, the day of the
/// demo's clock.
const READ_AT_MS: u64 = 1_796_112_000_000;

/// A core at rest with a fresh reading.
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
            Event::WeatherChanged {
                reading: Some(WeatherReading {
                    place: "Lyon, Auvergne-Rhône-Alpes, France".to_owned(),
                    temperature_c: 4,
                    sky: Sky::PartlyCloudy,
                    read_at_ms: Timestamp::new(READ_AT_MS),
                }),
            },
        )
        .done()
}
