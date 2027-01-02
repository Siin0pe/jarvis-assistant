//! The settings the model server launches with, « Lecture de l'écran »
//! (ADR-0242) and « Carte graphique » (ADR-0242): another value starts the
//! running server again.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{BetweenAnswers, EventBus, ModelsMoveGate, ProfileManager};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    Bytes, ContextSize, CoreSettings, Event, GraphicsChoice, LatencyStats, LaunchSettings,
    ModelEndpoint, ModelError, ModelHealth, ModelProfile, ModelProfileId, ModelServer,
    ModelsFolderInfo, ModelsFolderMove, ModelsFolderState, ProfileOrigin, ScreenReading, TurnId,
    TurnStatus,
};
use tokio::sync::watch;

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("standard"),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "standard.gguf".into(),
        mmproj: Some("mmproj.gguf".into()),
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

fn manager() -> (ProfileManager, Arc<MockModelServer>, EventBus) {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(vec![profile()], None));
    let bus = EventBus::new();
    let manager =
        ProfileManager::new(server.clone(), store.clone(), store.saved(), bus.clone()).unwrap();
    (manager, server, bus)
}

fn reading(screen_reading: ScreenReading) -> LaunchSettings {
    LaunchSettings {
        screen_reading,
        ..LaunchSettings::default()
    }
}

fn chosen(reading: ScreenReading) -> Event {
    Event::SettingsChanged {
        settings: CoreSettings {
            screen_reading: reading,
            ..CoreSettings::default()
        },
    }
}

fn on(graphics: GraphicsChoice) -> Event {
    Event::SettingsChanged {
        settings: CoreSettings {
            graphics,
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
    manager.follow_launch_settings(&bus, reading(ScreenReading::Precise));
    assert_eq!(server.launch_settings(), reading(ScreenReading::Precise));
    manager.start().await.unwrap();
    assert_eq!(server.starts().len(), 1);
}

#[tokio::test]
async fn another_reading_starts_the_running_server_again_with_it() {
    let (manager, server, bus) = manager();
    manager.follow_launch_settings(&bus, reading(ScreenReading::Fast));
    manager.start().await.unwrap();
    bus.publish(None, chosen(ScreenReading::Precise));
    assert!(started(&server, 2).await, "no restart");
    assert_eq!(server.launch_settings(), reading(ScreenReading::Precise));
    assert_eq!(server.starts(), [profile().name, profile().name]);
}

#[tokio::test]
async fn another_graphics_choice_starts_the_running_server_again_with_it() {
    let (manager, server, bus) = manager();
    manager.follow_launch_settings(&bus, LaunchSettings::default());
    manager.start().await.unwrap();
    bus.publish(None, on(GraphicsChoice::Processor));
    assert!(started(&server, 2).await, "no restart");
    assert_eq!(server.launch_settings().graphics, GraphicsChoice::Processor);
}

#[tokio::test]
async fn the_same_reading_starts_nothing_again() {
    let (manager, server, bus) = manager();
    manager.follow_launch_settings(&bus, reading(ScreenReading::Fast));
    manager.start().await.unwrap();
    bus.publish(None, chosen(ScreenReading::Fast));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(server.starts().len(), 1);
}

#[tokio::test]
async fn a_server_not_started_takes_the_reading_at_its_start() {
    let (manager, server, bus) = manager();
    manager.follow_launch_settings(&bus, reading(ScreenReading::Fast));
    bus.publish(None, chosen(ScreenReading::Precise));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(server.starts(), []);
    assert_eq!(server.launch_settings(), reading(ScreenReading::Precise));
}

/// A server that reads its settings, then loads its model until the test
/// lets it, as llama-server does.
#[derive(Default)]
struct LoadingServer {
    inner: MockModelServer,
    loading: watch::Sender<bool>,
}

#[async_trait]
impl ModelServer for LoadingServer {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.inner.start(profile).await?;
        let mut loading = self.loading.subscribe();
        loading.wait_for(|loading| !*loading).await.unwrap();
        Ok(())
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

/// The cards launched on when the user makes `choices` one after the other,
/// all but the first while the first one's model loads: `starts` are waited
/// for, then a moment for one too many.
async fn launched_on(choices: &[GraphicsChoice], starts: usize) -> Vec<GraphicsChoice> {
    let server = Arc::new(LoadingServer::default());
    let store = Arc::new(MockProfileStore::new(vec![profile()], None));
    let bus = EventBus::new();
    let saved = store.saved();
    let manager = ProfileManager::new(server.clone(), store, saved, bus.clone()).unwrap();
    manager.follow_launch_settings(&bus, LaunchSettings::default());
    manager.start().await.unwrap();
    server.loading.send_replace(true);
    for (made, choice) in choices.iter().enumerate() {
        bus.publish(None, on(*choice));
        if made == 0 {
            assert!(started(&server.inner, 2).await, "no restart");
        }
        // Given to the server, then refused by the running switch.
        while server.inner.launch_settings().graphics != *choice {
            tokio::task::yield_now().await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    server.loading.send_replace(false);
    assert!(
        started(&server.inner, starts).await,
        "no start after the load"
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    let launched = server.inner.launched();
    launched.iter().map(|settings| settings.graphics).collect()
}

#[tokio::test]
async fn a_choice_made_while_the_model_loads_starts_the_server_again_after() {
    use GraphicsChoice::{Automatic, Processor, Vulkan};
    assert_eq!(
        launched_on(&[Processor, Vulkan], 3).await,
        [Automatic, Processor, Vulkan]
    );
    // Only the last of them is launched.
    assert_eq!(
        launched_on(&[Processor, Automatic, Vulkan], 3).await,
        [Automatic, Processor, Vulkan]
    );
}

#[tokio::test]
async fn a_choice_taken_back_while_the_model_loads_starts_nothing_again() {
    use GraphicsChoice::{Automatic, Processor, Vulkan};
    assert_eq!(
        launched_on(&[Processor, Vulkan, Processor], 2).await,
        [Automatic, Processor]
    );
}

/// The orchestrator's place between two answers: refuses while one is under
/// way, and counts what it was asked.
#[derive(Debug, Default)]
struct Answering {
    under_way: AtomicBool,
    asked: AtomicUsize,
}

#[async_trait]
impl BetweenAnswers for Answering {
    async fn between_answers(&self, _ended: Option<TurnId>, restart: Box<dyn FnOnce() + Send>) {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if !self.under_way.load(Ordering::SeqCst) {
            restart();
        }
    }
}

/// A restart kills the server: under an answer, it would cut it.
#[tokio::test]
async fn a_choice_made_during_an_answer_starts_the_server_again_after_it() {
    let (manager, server, bus) = manager();
    let answers = Arc::new(Answering::default());
    manager.restart_between_answers(Arc::<Answering>::downgrade(&answers));
    manager.follow_launch_settings(&bus, LaunchSettings::default());
    manager.follow_context_size(&bus, ContextSize::default());
    manager.start().await.unwrap();
    answers.under_way.store(true, Ordering::SeqCst);
    bus.publish(None, on(GraphicsChoice::Processor));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(answers.asked.load(Ordering::SeqCst), 1);
    assert_eq!(server.starts().len(), 1, "the answer was cut");

    answers.under_way.store(false, Ordering::SeqCst);
    bus.publish(
        Some(TurnId::new("turn")),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    assert!(started(&server, 2).await, "no restart after the answer");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let launched: Vec<_> = server.launched().iter().map(|l| l.graphics).collect();
    assert_eq!(
        launched,
        [GraphicsChoice::Automatic, GraphicsChoice::Processor]
    );
}

#[tokio::test]
async fn a_choice_made_during_a_models_move_waits_for_its_end() {
    let (manager, server, bus) = manager();
    let gate = Arc::new(ModelsMoveGate::new());
    manager.guard_moves(Arc::clone(&gate));
    manager.follow_launch_settings(&bus, LaunchSettings::default());
    manager.follow_context_size(&bus, ContextSize::default());
    manager.start().await.unwrap();
    assert!(gate.begin());
    bus.publish(None, on(GraphicsChoice::Processor));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(server.starts().len(), 1);

    gate.end();
    bus.publish(
        None,
        Event::ModelsFolderState {
            state: ModelsFolderState {
                folder: ModelsFolderInfo {
                    folder: "models".to_owned(),
                    size_bytes: Bytes::new(0),
                    free_bytes: None,
                    present: true,
                    is_default: true,
                },
                moving: ModelsFolderMove::Cancelled,
            },
        },
    );
    assert!(started(&server, 2).await, "no restart after the move");
}
