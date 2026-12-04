//! The `ProfileManager` (JAR-43, EF-12) with the protocol's mock server and
//! store: start on the saved profile, switch, fall back on failure, keep
//! the choice across restarts.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{EventBus, ProfileError, ProfileManager, Profiles};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    CommandError, Event, EventEnvelope, Lang, ModelEndpoint, ModelError, ModelHealth, ModelProfile,
    ModelProfileId, ModelServer, NoticeLevel, ProfileKind,
};
use tokio::sync::{mpsc, watch};

fn profile(name: &str) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        kind: if name == "light" {
            ProfileKind::Light
        } else {
            ProfileKind::Standard
        },
        base_url: "http://127.0.0.1:8080".into(),
        model: format!("{name}.gguf"),
        mmproj: None,
        ctx_size: 32_768,
        local: true,
    }
}

fn id(name: &str) -> ModelProfileId {
    ModelProfileId::new(name)
}

struct Setup {
    manager: ProfileManager,
    server: Arc<MockModelServer>,
    store: Arc<MockProfileStore>,
    events: mpsc::UnboundedReceiver<EventEnvelope>,
}

/// `standard` and `light`, with `active` saved.
fn setup(active: Option<&str>) -> Setup {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light")],
        active.map(id),
    ));
    let bus = EventBus::new();
    let events = bus.subscribe();
    let manager = ProfileManager::load(server.clone(), store.clone(), bus, Lang::Fr).unwrap();
    Setup {
        manager,
        server,
        store,
        events,
    }
}

/// The next event that `wanted` accepts, within 5 s.
async fn next_event(
    events: &mut mpsc::UnboundedReceiver<EventEnvelope>,
    wanted: impl Fn(&Event) -> bool,
) -> Event {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let envelope = events.recv().await.expect("bus closed");
            if wanted(&envelope.event) {
                return envelope.event;
            }
        }
    })
    .await
    .expect("no such event")
}

fn changed_or_notice(event: &Event) -> bool {
    matches!(event, Event::ProfileChanged { .. } | Event::Notice { .. })
}

#[tokio::test]
async fn starts_on_the_saved_profile_or_the_first_one() {
    let saved = setup(Some("light"));
    assert_eq!(saved.manager.active().name, id("light"));
    saved.manager.start().await.unwrap();
    assert_eq!(saved.server.starts(), [id("light")]);

    let first = setup(None);
    assert_eq!(first.manager.active().name, id("standard"));
    assert_eq!(first.manager.all(), [profile("standard"), profile("light")]);
}

#[tokio::test]
async fn refuses_to_start_without_a_usable_profile() {
    let load = |profiles: Vec<ModelProfile>, active: Option<&str>| {
        ProfileManager::load(
            Arc::new(MockModelServer::default()),
            Arc::new(MockProfileStore::new(profiles, active.map(id))),
            EventBus::new(),
            Lang::Fr,
        )
    };
    assert!(matches!(
        load(Vec::new(), None),
        Err(ProfileError::NoProfile)
    ));
    // A removed profile is not replaced in silence by another one.
    assert!(matches!(
        load(vec![profile("standard")], Some("light")),
        Err(ProfileError::UnknownActive(name)) if name == id("light")
    ));
}

#[tokio::test]
async fn a_switch_restarts_the_server_then_records_and_publishes() {
    let mut s = setup(None);
    s.manager.start().await.unwrap();
    s.manager.select(&id("light")).await.unwrap();

    let event = next_event(&mut s.events, changed_or_notice).await;
    assert_eq!(
        event,
        Event::ProfileChanged {
            profile: id("light")
        }
    );
    assert_eq!(s.manager.active().name, id("light"));
    assert_eq!(s.store.active(), Some(id("light")));
    assert_eq!(s.server.starts(), [id("standard"), id("light")]);
}

#[tokio::test]
async fn a_failed_switch_goes_back_to_the_previous_model() {
    let mut s = setup(None);
    s.manager.start().await.unwrap();
    s.server.fail_profile(id("light"));
    s.manager.select(&id("light")).await.unwrap();

    let Event::Notice { notice } = next_event(&mut s.events, changed_or_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Error);
    assert_eq!(
        notice.text,
        "Le modèle « light » n'a pas pu démarrer, je reste sur le modèle « standard »."
    );
    assert!(notice.spoken);
    assert_eq!(s.manager.active().name, id("standard"));
    assert_eq!(s.store.active(), None);
    assert_eq!(
        s.server.starts(),
        [id("standard"), id("light"), id("standard")]
    );
    assert_eq!(s.server.health().await, ModelHealth::Ready);
}

#[tokio::test]
async fn says_so_when_neither_model_starts() {
    let mut s = setup(None);
    s.manager.start().await.unwrap();
    s.server.fail_profile(id("light"));
    s.server.fail_profile(id("standard"));
    s.manager.select(&id("light")).await.unwrap();

    let Event::Notice { notice } = next_event(&mut s.events, changed_or_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(
        notice.text,
        "Le modèle « light » n'a pas pu démarrer, et le modèle « standard » non plus."
    );
}

#[tokio::test]
async fn unknown_and_active_profiles_start_nothing() {
    let s = setup(None);
    assert_eq!(
        s.manager.select(&id("huge")).await,
        Err(CommandError::UnknownProfile {
            profile: id("huge")
        })
    );
    // The active profile: nothing to do, no restart.
    s.manager.select(&id("standard")).await.unwrap();
    tokio::task::yield_now().await;
    assert_eq!(s.server.starts(), []);
}

#[tokio::test]
async fn a_failed_record_keeps_the_switch_and_says_so() {
    let mut s = setup(None);
    s.store.fail_save(true);
    s.manager.select(&id("light")).await.unwrap();

    let Event::Notice { notice } = next_event(&mut s.events, changed_or_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Warning);
    assert_eq!(
        notice.text,
        "Je suis passé au modèle « light », mais je n'ai pas pu enregistrer ce choix."
    );
    let changed = next_event(&mut s.events, changed_or_notice).await;
    assert_eq!(
        changed,
        Event::ProfileChanged {
            profile: id("light")
        }
    );
    assert_eq!(s.manager.active().name, id("light"));
}

#[tokio::test]
async fn the_choice_survives_a_restart_of_jarvis() {
    let mut s = setup(None);
    s.manager.select(&id("light")).await.unwrap();
    next_event(&mut s.events, changed_or_notice).await;

    // A new manager over the same saved file, as at the next start.
    let restarted = ProfileManager::load(
        Arc::new(MockModelServer::default()),
        s.store.clone(),
        EventBus::new(),
        Lang::Fr,
    )
    .unwrap();
    assert_eq!(restarted.active().name, id("light"));
}

/// A server whose `start` waits until the test opens it: a switch in
/// progress.
#[derive(Default)]
struct HeldServer {
    inner: MockModelServer,
    open: watch::Sender<bool>,
}

#[async_trait]
impl ModelServer for HeldServer {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        let mut open = self.open.subscribe();
        open.wait_for(|open| *open).await.expect("server dropped");
        self.inner.start(profile).await
    }
    async fn stop(&self) -> Result<(), ModelError> {
        self.inner.stop().await
    }
    async fn health(&self) -> ModelHealth {
        self.inner.health().await
    }
    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.inner.health_updates()
    }
    async fn endpoint(&self) -> Option<ModelEndpoint> {
        self.inner.endpoint().await
    }
}

/// A server whose `start` panics on `light`: a bug in the switch.
#[derive(Default)]
struct PanickingServer {
    inner: MockModelServer,
}

#[async_trait]
impl ModelServer for PanickingServer {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        assert_ne!(profile.name, id("light"), "a bug in the server");
        self.inner.start(profile).await
    }
    async fn stop(&self) -> Result<(), ModelError> {
        self.inner.stop().await
    }
    async fn health(&self) -> ModelHealth {
        self.inner.health().await
    }
    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.inner.health_updates()
    }
    async fn endpoint(&self) -> Option<ModelEndpoint> {
        self.inner.endpoint().await
    }
}

#[tokio::test]
async fn a_panic_in_the_switch_is_said_and_frees_the_next_one() {
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light")],
        None,
    ));
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let manager =
        ProfileManager::load(Arc::new(PanickingServer::default()), store, bus, Lang::Fr).unwrap();

    manager.select(&id("light")).await.unwrap();
    let Event::Notice { notice } = next_event(&mut events, changed_or_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Error);
    assert_eq!(notice.text, "Le changement de modèle a échoué.");
    // The guard ended the switch: the next one is accepted.
    tokio::time::timeout(Duration::from_secs(5), async {
        while manager.select(&id("standard")).await.is_err() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the failed switch never ended");
}

#[tokio::test]
async fn one_switch_at_a_time() {
    let server = Arc::new(HeldServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light"), profile("tiny")],
        None,
    ));
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let manager = ProfileManager::load(server.clone(), store, bus, Lang::En).unwrap();

    manager.select(&id("light")).await.unwrap();
    assert!(matches!(
        manager.select(&id("tiny")).await,
        Err(CommandError::InvalidArgument { .. })
    ));

    server.open.send_replace(true);
    let changed = next_event(&mut events, changed_or_notice).await;
    assert_eq!(
        changed,
        Event::ProfileChanged {
            profile: id("light")
        }
    );
    // Once it is over, the next switch is accepted.
    tokio::time::timeout(Duration::from_secs(5), async {
        while manager.select(&id("tiny")).await.is_err() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the first switch never ended");
    let changed = next_event(&mut events, changed_or_notice).await;
    assert_eq!(
        changed,
        Event::ProfileChanged {
            profile: id("tiny")
        }
    );
}
