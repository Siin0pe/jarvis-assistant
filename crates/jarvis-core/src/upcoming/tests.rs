use jarvis_protocol::{Event, PluginId, Timestamp, UpcomingItem};
use tokio::sync::broadcast::Receiver;

use super::Upcoming;
use super::board::LATEST_MS;
use crate::events::EventBus;

fn item(at_ms: u64, title: &str) -> UpcomingItem {
    UpcomingItem {
        at_ms: Timestamp::new(at_ms),
        title: title.to_owned(),
    }
}

/// Every `upcoming.changed` published since the last call.
fn published(events: &mut Receiver<jarvis_protocol::EventEnvelope>) -> Vec<Option<UpcomingItem>> {
    let mut found = Vec::new();
    while let Ok(envelope) = events.try_recv() {
        if let Event::UpcomingChanged { next } = envelope.event {
            found.push(next);
        }
    }
    found
}

#[test]
fn the_nearest_item_is_published_only_when_it_changes() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let upcoming = Upcoming::new(bus);
    let (first, second) = (PluginId::new("a"), PluginId::new("b"));
    upcoming.open(&first);
    upcoming.open(&second);
    upcoming.set(&first, None);
    assert_eq!(published(&mut events), []);
    upcoming.set(&first, Some(item(20, "later")));
    upcoming.set(&first, Some(item(20, "later")));
    upcoming.set(&second, Some(item(10, "sooner")));
    upcoming.set(&first, Some(item(30, "later still")));
    assert_eq!(
        published(&mut events),
        [Some(item(20, "later")), Some(item(10, "sooner"))]
    );
    upcoming.close(&second);
    upcoming.set(&first, None);
    assert_eq!(
        published(&mut events),
        [Some(item(30, "later still")), None]
    );
}

#[test]
fn a_stopped_plugin_removes_its_value() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let upcoming = Upcoming::new(bus);
    let plugin = PluginId::new("a");
    upcoming.open(&plugin);
    upcoming.set(&plugin, Some(item(10, "x")));
    upcoming.close(&plugin);
    // Still queued when it stopped.
    upcoming.set(&plugin, Some(item(10, "x")));
    assert_eq!(published(&mut events), [Some(item(10, "x")), None]);
}

#[test]
fn a_time_no_date_holds_is_taken_as_nothing() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let upcoming = Upcoming::new(bus);
    let plugin = PluginId::new("a");
    upcoming.open(&plugin);
    upcoming.set(&plugin, Some(item(LATEST_MS, "last")));
    upcoming.set(&plugin, Some(item(LATEST_MS + 1, "past every date")));
    assert_eq!(
        published(&mut events),
        [Some(item(LATEST_MS, "last")), None]
    );
}

#[test]
fn a_long_title_is_cut_and_kept() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let upcoming = Upcoming::new(bus);
    let plugin = PluginId::new("a");
    upcoming.open(&plugin);
    upcoming.set(&plugin, Some(item(10, &"é".repeat(301))));
    assert_eq!(published(&mut events), [Some(item(10, &"é".repeat(300)))]);
}
