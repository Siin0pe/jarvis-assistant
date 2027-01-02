//! The `ProfileManager` (EF-12) with the protocol's mock server and
//! store: start on the saved profile, switch, fall back on failure, keep
//! the choice across restarts.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{
    Cards, Clock, EventBus, Memory, Orchestrator, OrchestratorConfig, OrchestratorPorts,
    ProfileError, ProfileManager, Profiles, SessionManager, SpokenAnswer,
};
use jarvis_protocol::mock::{
    MockEngine, MockMemoryStore, MockModelServer, MockProfileStore, MockSessionStore,
    MockSettingsStore, MockVoiceLink,
};
use jarvis_protocol::{
    CommandError, CoreSettings, Event, EventEnvelope, Lang, LaunchSettings, ModelEndpoint,
    ModelError, ModelHealth, ModelProfile, ModelProfileId, ModelServer, NoticeLevel,
    PermissionRequest, PlanId, ProfileOrigin, Theme, TurnId, UserDecision,
};
use tokio::sync::broadcast;
use tokio::sync::watch;

fn profile(name: &str) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: format!("{name}.gguf"),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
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
    bus: EventBus,
    events: broadcast::Receiver<EventEnvelope>,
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
    let manager =
        ProfileManager::new(server.clone(), store.clone(), store.saved(), bus.clone()).unwrap();
    Setup {
        manager,
        server,
        store,
        bus,
        events,
    }
}

/// The next event that `wanted` accepts, within 5 s.
async fn next_event(
    events: &mut broadcast::Receiver<EventEnvelope>,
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

fn is_notice(event: &Event) -> bool {
    matches!(event, Event::Notice { .. })
}

/// The next `model.health`, within 5 s.
async fn next_health(events: &mut broadcast::Receiver<EventEnvelope>) -> ModelHealth {
    let Event::ModelHealth { health } =
        next_event(events, |event| matches!(event, Event::ModelHealth { .. })).await
    else {
        panic!("a model.health was expected");
    };
    health
}

/// A clock that never moves: no turn runs in these tests.
#[derive(Debug)]
struct ZeroClock;

impl Clock for ZeroClock {
    fn now(&self) -> jarvis_protocol::Timestamp {
        jarvis_protocol::Timestamp::new(0)
    }
}

/// No validation card is ever open: no turn runs in these tests.
struct NoCards;

impl Cards for NoCards {
    fn decide_open(&self, _: &TurnId, _: UserDecision, _: &[PlanId]) -> SpokenAnswer {
        SpokenAnswer::NoCard
    }

    fn pending(&self) -> Vec<PermissionRequest> {
        Vec::new()
    }

    fn close_turn(&self, _turn_id: &TurnId) {}
}

/// An orchestrator over `manager` that relays `server`'s health on `bus`:
/// the model states and the notice a `down` one publishes.
fn relay_over(
    manager: &ProfileManager,
    server: &dyn ModelServer,
    bus: &EventBus,
) -> Arc<Orchestrator> {
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: Arc::new(MockEngine::new(Vec::new(), Duration::ZERO)),
            judge: Arc::new(jarvis_protocol::mock::MockSpeechJudge::new(Vec::new())),
            voice: Arc::new(MockVoiceLink::default()),
            profiles: Arc::new(manager.clone()) as Arc<dyn Profiles>,
            cards: Arc::new(NoCards),
            settings: Arc::new(MockSettingsStore::new(false)),
            sessions: Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
            memory: Arc::new(Memory::new(Arc::new(MockMemoryStore::new()))),
            clock: Arc::new(ZeroClock),
        },
        bus.clone(),
        OrchestratorConfig {
            settings: CoreSettings::default(),
            time_zone: "Europe/Paris".into(),
            os: "freebsd".into(),
            folders: Arc::default(),
        },
    ));
    // The relay runs as long as the server publishes; its task does not
    // need the orchestrator to live.
    drop(orchestrator.relay_model_health(server));
    orchestrator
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
        let store = Arc::new(MockProfileStore::new(profiles, active.map(id)));
        ProfileManager::new(
            Arc::new(MockModelServer::default()),
            store.clone(),
            store.saved(),
            EventBus::new(),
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
    let mut running = s.manager.switch_running();
    let ended = tokio::time::timeout(Duration::from_secs(5), running.wait_for(|running| !running))
        .await
        .map(|ended| ended.is_ok());
    assert_eq!(ended, Ok(true), "the switch never ended");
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
async fn a_down_server_is_announced_once_and_the_active_profile_restarts_it() {
    let mut s = setup(None);
    let _orchestrator = relay_over(&s.manager, s.server.as_ref(), &s.bus);
    // The relay tells the HUD the server's state.
    assert_eq!(next_health(&mut s.events).await, ModelHealth::Stopped);

    // The server gave up: one notice says so, aloud.
    s.server.set_health(ModelHealth::Down {
        reason: "gave up after 3 restarts".into(),
    });
    assert!(matches!(
        next_health(&mut s.events).await,
        ModelHealth::Down { .. }
    ));
    let Event::Notice { notice } = next_event(&mut s.events, is_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.spoken);
    assert_eq!(notice.plugin_id, None);
    assert_eq!(
        notice.text,
        "Le modèle est arrêté. Relance-le dans les réglages."
    );
    // One notice for one transition: still `down`, with another reason, is
    // relayed without a second one.
    s.server.set_health(ModelHealth::Down {
        reason: "still down".into(),
    });
    next_health(&mut s.events).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    while let Ok(envelope) = s.events.try_recv() {
        assert!(
            !matches!(envelope.event, Event::Notice { .. }),
            "a second notice"
        );
    }

    // Choosing the active profile starts the server again.
    s.manager.select(&id("standard")).await.unwrap();
    assert_eq!(next_health(&mut s.events).await, ModelHealth::Ready);
    assert_eq!(s.server.starts(), [id("standard")]);

    // Ready now: the same choice does nothing.
    s.manager.select(&id("standard")).await.unwrap();
    tokio::task::yield_now().await;
    assert_eq!(s.server.starts(), [id("standard")]);
}

#[tokio::test]
async fn a_failed_restart_of_the_active_profile_says_so() {
    let mut s = setup(None);
    s.server.set_health(ModelHealth::Down {
        reason: "gave up after 3 restarts".into(),
    });
    s.server.fail_start(Some("still broken".into()));
    s.manager.select(&id("standard")).await.unwrap();

    let Event::Notice { notice } = next_event(&mut s.events, is_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.spoken);
    assert_eq!(notice.text, "Le modèle « standard » n'a pas pu redémarrer.");
    assert_eq!(s.server.starts(), [id("standard")]);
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
        "Je suis passé au modèle « light », mais je reprendrai l'ancien au prochain démarrage."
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
async fn a_profile_notice_follows_a_language_change_on_the_bus() {
    let mut s = setup(None);
    s.bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    s.store.fail_save(true);
    s.manager.select(&id("light")).await.unwrap();

    let Event::Notice { notice } = next_event(&mut s.events, is_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(
        notice.text,
        "I switched to the model “light”, but I will be back on the old one at the next start."
    );
}

#[tokio::test]
async fn the_choice_survives_a_restart_of_jarvis() {
    let mut s = setup(None);
    s.manager.select(&id("light")).await.unwrap();
    next_event(&mut s.events, changed_or_notice).await;

    // A new manager over the same saved file, as at the next start.
    let restarted = ProfileManager::new(
        Arc::new(MockModelServer::default()),
        s.store.clone(),
        s.store.saved(),
        EventBus::new(),
    )
    .unwrap();
    assert_eq!(restarted.active().name, id("light"));
}

/// A server whose `start` waits until the test opens it: a switch in
/// progress. With `only`, the starts of the other profiles do not wait.
#[derive(Default)]
struct HeldServer {
    inner: MockModelServer,
    open: watch::Sender<bool>,
    only: Option<ModelProfileId>,
}

#[async_trait]
impl ModelServer for HeldServer {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        if self.only.as_ref().is_none_or(|only| *only == profile.name) {
            let mut open = self.open.subscribe();
            open.wait_for(|open| *open).await.expect("server dropped");
        }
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
    fn restart_silent(&self, silent: &ModelEndpoint) {
        self.inner.restart_silent(silent);
    }
    fn launch_with(&self, settings: LaunchSettings) {
        self.inner.launch_with(settings);
    }
    fn launched_with_other_settings(&self) -> bool {
        self.inner.launched_with_other_settings()
    }
}

#[tokio::test]
async fn a_switch_is_running_until_its_model_has_started() {
    let server = Arc::new(HeldServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light")],
        None,
    ));
    let saved = store.saved();
    let manager = ProfileManager::new(server.clone(), store, saved, EventBus::new()).unwrap();

    manager.select(&id("light")).await.unwrap();
    let mut running = manager.switch_running();
    assert!(
        *running.borrow(),
        "the start is held: the switch still runs"
    );

    server.open.send_replace(true);
    let ended = tokio::time::timeout(Duration::from_secs(5), running.wait_for(|running| !running))
        .await
        .map(|ended| ended.is_ok());
    assert_eq!(ended, Ok(true), "the switch never ended");
    assert_eq!(manager.active().name, id("light"));
}

#[tokio::test]
async fn a_failed_switch_is_told_in_the_language_chosen_while_the_previous_model_loads() {
    let server = Arc::new(HeldServer {
        only: Some(id("standard")),
        ..HeldServer::default()
    });
    server.inner.fail_profile(id("light"));
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light")],
        None,
    ));
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let saved = store.saved();
    let manager = ProfileManager::new(server.clone(), store, saved, bus.clone()).unwrap();

    manager.select(&id("light")).await.unwrap();
    // The new model has failed, so the previous one is loading: held.
    tokio::time::timeout(Duration::from_secs(5), async {
        while server.inner.starts().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the new model was not tried");
    bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    server.open.send_replace(true);

    let Event::Notice { notice } = next_event(&mut events, is_notice).await else {
        panic!("a notice was expected");
    };
    assert_eq!(
        notice.text,
        "The model “light” could not start, I am staying on “standard”."
    );
}

#[tokio::test]
async fn one_switch_at_a_time() {
    let server = Arc::new(HeldServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light"), profile("tiny")],
        None,
    ));
    let bus = EventBus::with_theme_and_language(Theme::default(), Lang::En);
    let mut events = bus.subscribe();
    let saved = store.saved();
    let manager = ProfileManager::new(server.clone(), store, saved, bus).unwrap();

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

#[tokio::test]
async fn a_down_during_a_switch_is_left_to_the_switch_to_tell() {
    let server = Arc::new(HeldServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![profile("standard"), profile("light")],
        None,
    ));
    let bus = EventBus::with_theme_and_language(Theme::default(), Lang::En);
    let mut events = bus.subscribe();
    let saved = store.saved();
    let manager = ProfileManager::new(server.clone(), store, saved, bus.clone()).unwrap();
    let _orchestrator = relay_over(&manager, server.as_ref(), &bus);
    next_health(&mut events).await;

    manager.select(&id("light")).await.unwrap();
    server.inner.set_health(ModelHealth::Down {
        reason: "the new model did not load".into(),
    });
    next_health(&mut events).await;
    // The relay's notice would follow its `model.health` at once.
    tokio::time::sleep(Duration::from_millis(50)).await;
    while let Ok(envelope) = events.try_recv() {
        assert!(!is_notice(&envelope.event), "{:?}", envelope.event);
    }
}
