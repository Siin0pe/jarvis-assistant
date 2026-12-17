//! « Lecture de l'écran » (`CoreSettings::screen_reading`, ADR-0088): the
//! model server launches with the reading chosen, and another reading
//! starts the running server again.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{EventBus, ProfileManager};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    CoreSettings, Event, Lang, ModelProfile, ModelProfileId, ProfileKind, ScreenReading,
};

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("standard"),
        kind: ProfileKind::Standard,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "standard.gguf".into(),
        mmproj: Some("mmproj.gguf".into()),
        model_id: None,
        mmproj_id: None,
        model_path: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

fn manager() -> (ProfileManager, Arc<MockModelServer>, EventBus) {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(vec![profile()], None));
    let bus = EventBus::new();
    let manager = ProfileManager::new(
        server.clone(),
        store.clone(),
        store.saved(),
        bus.clone(),
        Lang::Fr,
    )
    .unwrap();
    (manager, server, bus)
}

fn chosen(reading: ScreenReading) -> Event {
    Event::SettingsChanged {
        settings: CoreSettings {
            screen_reading: reading,
            ..CoreSettings::default()
        },
    }
}

/// Waits up to 5 s for the server to have started `count` times.
async fn started(server: &MockModelServer, count: usize) -> bool {
    for _ in 0..500 {
        if server.starts().len() >= count {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

#[tokio::test]
async fn the_server_launches_with_the_reading_of_the_settings() {
    let (manager, server, bus) = manager();
    manager.follow_screen_reading(&bus, ScreenReading::Precise);
    assert_eq!(server.reading(), ScreenReading::Precise);
    manager.start().await.unwrap();
    assert_eq!(server.starts().len(), 1);
}

#[tokio::test]
async fn another_reading_starts_the_running_server_again_with_it() {
    let (manager, server, bus) = manager();
    manager.follow_screen_reading(&bus, ScreenReading::Fast);
    manager.start().await.unwrap();
    bus.publish(None, chosen(ScreenReading::Precise));
    assert!(started(&server, 2).await, "no restart");
    assert_eq!(server.reading(), ScreenReading::Precise);
    assert_eq!(server.starts(), [profile().name, profile().name]);
}

#[tokio::test]
async fn the_same_reading_starts_nothing_again() {
    let (manager, server, bus) = manager();
    manager.follow_screen_reading(&bus, ScreenReading::Fast);
    manager.start().await.unwrap();
    bus.publish(None, chosen(ScreenReading::Fast));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(server.starts().len(), 1);
}

#[tokio::test]
async fn a_server_not_started_takes_the_reading_at_its_start() {
    let (manager, server, bus) = manager();
    manager.follow_screen_reading(&bus, ScreenReading::Fast);
    bus.publish(None, chosen(ScreenReading::Precise));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(server.starts(), []);
    assert_eq!(server.reading(), ScreenReading::Precise);
}
