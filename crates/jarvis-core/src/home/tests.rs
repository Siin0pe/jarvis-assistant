use jarvis_protocol::{Event, HomeEntry, HomeLine, HomeOpen, Lang, Localized, PluginId, Timestamp};
use tokio::sync::broadcast::Receiver;

use super::board::{HomeBoard, HomeDecl, LATEST_MS};
use crate::events::EventBus;

fn line(text: &str) -> HomeLine {
    HomeLine {
        lead: None,
        text: Localized::new(text),
        until_ms: None,
        open: None,
    }
}

fn plugin_decl() -> HomeDecl {
    HomeDecl {
        line: true,
        window: true,
        credit: true,
    }
}

/// Every `home.changed` published since the last call.
fn published(
    events: &mut Receiver<jarvis_protocol::EventEnvelope>,
) -> Vec<Vec<jarvis_protocol::HomeEntry>> {
    let mut found = Vec::new();
    while let Ok(envelope) = events.try_recv() {
        if let Event::HomeChanged { lines } = envelope.event {
            found.push(lines);
        }
    }
    found
}

#[test]
fn one_line_per_source_in_source_order_and_only_when_it_changes() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let home = HomeBoard::new(bus);
    let (first, second) = (PluginId::new("a"), PluginId::new("b"));
    home.open(&first, plugin_decl());
    home.open(&second, plugin_decl());
    assert_eq!(published(&mut events), [] as [Vec<HomeEntry>; 0]);
    home.set(&first, Some(line("first")));
    home.set(&first, Some(line("first")));
    home.set(&second, Some(line("second")));
    let both = published(&mut events);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0].len(), 1);
    assert_eq!(both[0][0].text.get(Lang::En), "first");
    assert_eq!(both[1].len(), 2);
    assert_eq!(both[1][0].source, first);
    assert_eq!(both[1][1].source, second);
    home.set(&first, Some(line("changed")));
    assert_eq!(published(&mut events)[0][0].text.get(Lang::En), "changed");
}

#[test]
fn a_stopped_source_loses_its_line() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let home = HomeBoard::new(bus);
    let plugin = PluginId::new("a");
    home.open(&plugin, plugin_decl());
    home.set(&plugin, Some(line("x")));
    home.close(&plugin);
    home.set(&plugin, Some(line("x")));
    let events = published(&mut events);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].len(), 1);
    assert_eq!(events[1], [] as [HomeEntry; 0]);
}

#[test]
fn an_undeclared_line_or_open_is_dropped() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let home = HomeBoard::new(bus);
    let plugin = PluginId::new("a");
    home.open(&plugin, HomeDecl::default());
    home.set(&plugin, Some(line("not declared")));
    assert_eq!(published(&mut events), [] as [Vec<HomeEntry>; 0]);
    home.close(&plugin);
    home.open(&plugin, plugin_decl());
    let mut opens = line("x");
    opens.open = Some(HomeOpen::Window);
    home.set(&plugin, Some(opens));
    let led = published(&mut events);
    assert_eq!(led[0][0].open, Some(HomeOpen::Window));
    home.close(&plugin);
    home.open(
        &plugin,
        HomeDecl {
            line: true,
            window: false,
            credit: false,
        },
    );
    let mut bad = line("x");
    bad.open = Some(HomeOpen::Credit);
    home.set(&plugin, Some(bad));
    let led = published(&mut events);
    assert_eq!(led.last().unwrap().as_slice(), &[] as &[HomeEntry]);
}

#[test]
fn a_line_past_every_date_is_dropped_and_a_long_text_cut() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let home = HomeBoard::new(bus);
    let plugin = PluginId::new("a");
    home.open(&plugin, plugin_decl());
    let mut late = line("late");
    late.until_ms = Some(Timestamp::new(LATEST_MS + 1));
    home.set(&plugin, Some(late));
    assert_eq!(published(&mut events), [] as [Vec<HomeEntry>; 0]);
    home.set(&plugin, Some(line(&"é".repeat(301))));
    let led = published(&mut events);
    assert_eq!(led[0][0].text.get(Lang::En).chars().count(), 300);
}

#[test]
fn a_plugin_that_reads_its_line_declares_one() {
    let manifest = jarvis_protocol::PluginManifest::from_toml(
        "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\npermissions = [\"network\"]\n[home]\nread = { tool = \"list_events\", arguments = { orderBy = \"startTime\" } }\n",
    )
    .expect("a valid manifest");
    assert!(HomeDecl::plugin(&manifest).line);
}
