//! The generic line under the clock (JAR-824): a test function added here
//! declares its line in its manifest and displays it, with no change in the
//! core.

use jarvis_protocol::{
    Event, HomeEntry, HomeLine, Localized, PluginHomeLine, PluginId, PluginNoticeMessage,
    PluginPermission,
};

use crate::support::mcp::{FakeLauncher, FakePluginStore};
use crate::support::plugin_host::{WAIT, next, plugin, setup};

#[tokio::test]
async fn a_test_plugin_declares_and_shows_its_line() {
    let launcher = FakeLauncher::with(&[("scene", &[])]);
    let mut s = setup(
        launcher,
        vec![plugin(
            "jarvis.scene",
            "scene",
            true,
            vec![PluginPermission::Notify],
        )],
        FakePluginStore::default(),
    );
    s.host.start();
    let sender = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(sender) = s.launcher.notices.lock().clone() {
                return sender;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the plugin started");
    let id = PluginId::new("jarvis.scene");
    let line = HomeLine {
        lead: Some(Localized::en_fr("At", "À")),
        text: Localized::en_fr("A line of the test", "Une ligne du test"),
        until_ms: None,
        open: None,
    };
    sender
        .send((
            id.clone(),
            PluginNoticeMessage::Home(PluginHomeLine {
                line: Some(line.clone()),
            }),
        ))
        .await
        .expect("the notice channel is open");
    let lines = next(&mut s.events, |event| match event {
        Event::HomeChanged { lines } => Some(lines),
        _ => None,
    })
    .await;
    assert_eq!(
        lines,
        [HomeEntry {
            source: id,
            lead: line.lead,
            text: line.text,
            until_ms: line.until_ms,
            open: line.open,
        }]
    );
}
