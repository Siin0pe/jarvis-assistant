//! The weather of the user's city (JAR-542, ADR-0185): a running plugin
//! pushes its latest reading, and the latest of them is published
//! (`weather.changed`) when it changes. The place is only shown, never logged.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{Event, PluginId, WeatherReading};
use parking_lot::Mutex;

use crate::events::EventBus;
use crate::upcoming::LATEST_MS;

/// A reading behind the held one by this much did not merely arrive late: the
/// clock was set back (the screen's stale age, docs/rules/numbers.md).
const CLOCK_BACK_MS: u64 = 60 * 60 * 1_000;

/// A place's most characters; a longer one is cut, never refused.
const PLACE_CHARS: usize = 300;

/// The latest reading of the plugins that run. Cloned to each part that
/// changes it; all share one state.
#[derive(Debug, Clone)]
pub(crate) struct WeatherBoard {
    bus: EventBus,
    /// Held while a change is published, so the events keep its order.
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    /// The running plugins, each with its latest reading.
    sources: BTreeMap<PluginId, Option<WeatherReading>>,
    /// What was published last.
    published: Option<WeatherReading>,
}

impl WeatherBoard {
    /// No plugin, nothing published.
    pub(crate) fn new(bus: EventBus) -> Self {
        Self {
            bus,
            state: Arc::default(),
        }
    }

    /// `plugin_id` starts, or starts again: what an earlier run read goes,
    /// as its city may have changed.
    pub(crate) fn open(&self, plugin_id: &PluginId) {
        let mut state = self.state.lock();
        state.sources.insert(plugin_id.clone(), None);
        self.publish(&mut state);
    }

    /// `plugin_id` stopped: its reading goes, and nothing it still has queued
    /// is taken.
    pub(crate) fn close(&self, plugin_id: &PluginId) {
        let mut state = self.state.lock();
        state.sources.remove(plugin_id);
        self.publish(&mut state);
    }

    /// Takes a reading of `plugin_id`. Dropped when the plugin does not run,
    /// or when it is a little older than the one held: two notifications may
    /// arrive reversed.
    pub(crate) fn set(&self, plugin_id: &PluginId, mut reading: WeatherReading) {
        let mut state = self.state.lock();
        let Some(source) = state.sources.get_mut(plugin_id) else {
            tracing::debug!(plugin_id = %plugin_id, "weather of a stopped plugin dropped");
            return;
        };
        if reading.read_at_ms.get() > LATEST_MS {
            tracing::warn!(plugin_id = %plugin_id, "weather read past every date dropped");
            return;
        }
        if source.as_ref().is_some_and(|held| {
            held.read_at_ms
                .get()
                .checked_sub(reading.read_at_ms.get())
                .is_some_and(|behind| behind > 0 && behind < CLOCK_BACK_MS)
        }) {
            return;
        }
        if let Some((end, _)) = reading.place.char_indices().nth(PLACE_CHARS) {
            reading.place.truncate(end);
        }
        *source = Some(reading);
        self.publish(&mut state);
    }

    /// Publishes the latest reading when it is not the one published last.
    fn publish(&self, state: &mut State) {
        let latest = state
            .sources
            .values()
            .flatten()
            .max_by_key(|reading| reading.read_at_ms);
        if latest == state.published.as_ref() {
            return;
        }
        // The state keeps its copy, to publish only what changes.
        state.published = latest.cloned();
        let reading = state.published.clone();
        self.bus.publish(None, Event::WeatherChanged { reading });
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{Sky, Timestamp};
    use tokio::sync::broadcast::error::TryRecvError;

    use super::{
        CLOCK_BACK_MS, Event, EventBus, LATEST_MS, PLACE_CHARS, PluginId, WeatherBoard,
        WeatherReading,
    };

    fn reading(read_at: u64, place: &str) -> WeatherReading {
        WeatherReading {
            place: place.to_owned(),
            temperature_c: 4,
            sky: Sky::Rain,
            read_at_ms: Timestamp::new(read_at),
        }
    }

    #[test]
    fn publishes_each_change_and_forgets_a_stopped_plugin() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let board = WeatherBoard::new(bus);
        let plugin = PluginId::new("jarvis.weather");
        // A plugin that does not run yet: nothing is taken.
        board.set(&plugin, reading(1, "Lyon"));
        board.open(&plugin);
        assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);

        board.set(&plugin, reading(2, "Lyon"));
        // Repeated each minute by the plugin: published once.
        board.set(&plugin, reading(2, "Lyon"));
        // Older, arrived late: the held one stays.
        board.set(&plugin, reading(1, "Paris"));
        board.close(&plugin);
        board.set(&plugin, reading(3, "Lyon"));

        let Event::WeatherChanged { reading: first } = events.try_recv().unwrap().event else {
            panic!("expected weather.changed")
        };
        assert_eq!(first, Some(reading(2, "Lyon")));
        assert_eq!(
            events.try_recv().unwrap().event,
            Event::WeatherChanged { reading: None }
        );
        assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);
    }

    #[test]
    fn takes_a_reading_made_after_the_clock_was_set_back() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let board = WeatherBoard::new(bus);
        let plugin = PluginId::new("jarvis.weather");
        board.open(&plugin);
        board.set(&plugin, reading(CLOCK_BACK_MS + 1, "Lyon"));
        board.set(&plugin, reading(1, "Paris"));
        events.try_recv().unwrap();
        assert_eq!(
            events.try_recv().unwrap().event,
            Event::WeatherChanged {
                reading: Some(reading(1, "Paris"))
            }
        );
    }

    #[test]
    fn cuts_a_long_place_and_drops_a_time_past_every_date() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let board = WeatherBoard::new(bus);
        let plugin = PluginId::new("jarvis.weather");
        board.open(&plugin);
        board.set(&plugin, reading(LATEST_MS + 1, "Lyon"));
        assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);
        board.set(&plugin, reading(1, &"é".repeat(PLACE_CHARS + 1)));
        let Event::WeatherChanged { reading: Some(cut) } = events.try_recv().unwrap().event else {
            panic!("expected a reading")
        };
        assert_eq!(cut.place.chars().count(), PLACE_CHARS);
    }
}
