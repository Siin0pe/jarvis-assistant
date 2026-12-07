//! The light theme switched on, then off, as the core publishes it
//! (JAR-154): `theme.select` is recorded and `theme.changed` goes out at
//! once (JAR-149).

use crate::event::{Event, EventEnvelope};
use crate::ids::ModelProfileId;
use crate::model::ModelHealth;
use crate::theme::{Appearance, Theme};

use super::script::Script;

/// The Jarvis colors, in `appearance`.
fn changed(appearance: Appearance) -> Event {
    Event::ThemeChanged {
        theme: Theme {
            plugin_id: None,
            appearance,
        },
    }
}

/// A core at rest in the dark theme; the user turns the light theme on 1 s
/// in, and off again 3 s later.
#[must_use]
pub fn theme_switch() -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            0,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            0,
            Event::ProfileChanged {
                profile: ModelProfileId::new("standard"),
            },
        )
        .after(0, changed(Appearance::Dark))
        .after(1_000, changed(Appearance::Light))
        .after(3_000, changed(Appearance::Dark))
        .done()
}
