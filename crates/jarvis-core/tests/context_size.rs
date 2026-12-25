//! « Contexte » (`CoreSettings::context_size`): the model server launches at
//! the size the choice and the card give, falls back to 32k once, and
//! another size starts it again.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{BetweenAnswers, EventBus, ModelReady, ModelsMoveGate, ProfileManager, Profiles};
use jarvis_protocol::mock::MockProfileStore;
use jarvis_protocol::{
    Bytes, CatalogueModel, ContextSize, CoreSettings, Event, EventEnvelope, Gib, Lang,
    LatencyStats, Mib, ModelEndpoint, ModelError, ModelHealth, ModelProfile, ModelProfileId,
    ModelServer, ModelStrength, ModelsFolderInfo, ModelsFolderMove, ModelsFolderState,
    ProfileOrigin, ScreenReading, TurnId, TurnStatus, UserInput,
};
use parking_lot::Mutex;
use tokio::sync::{broadcast, watch};

const K32: u32 = 32_768;
const K128: u32 = 131_072;

/// How a launch of [`Card`] ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Launch {
    Ready,
    /// Every size above 32k fails.
    OnlySmall,
    Never,
    Cancelled,
}

/// A model server that records the context of each launch.
#[derive(Debug)]
struct Card {
    launches: Mutex<Vec<(String, u32)>>,
    how: Mutex<Launch>,
    health: watch::Sender<ModelHealth>,
    /// Closed, a launch waits.
    open: watch::Sender<bool>,
}

impl Card {
    fn new(how: Launch) -> Arc<Self> {
        Arc::new(Self {
            launches: Mutex::default(),
            how: Mutex::new(how),
            health: watch::Sender::new(ModelHealth::Stopped),
            open: watch::Sender::new(true),
        })
    }

    fn sizes(&self) -> Vec<u32> {
        self.launches.lock().iter().map(|(_, size)| *size).collect()
    }
}

#[async_trait]
impl ModelServer for Card {
    async fn start(&self, profile: &ModelProfile) -> Result<(), ModelError> {
        self.launches
            .lock()
            .push((profile.name.as_str().to_owned(), profile.ctx_size));
        self.health.send_replace(ModelHealth::Starting);
        let mut open = self.open.subscribe();
        open.wait_for(|open| *open).await.unwrap();
        let outcome = match *self.how.lock() {
            Launch::Ready => Ok(()),
            Launch::OnlySmall if profile.ctx_size <= K32 => Ok(()),
            Launch::OnlySmall | Launch::Never => Err(ModelError::Start("no room".to_owned())),
            Launch::Cancelled => Err(ModelError::Cancelled),
        };
        self.health.send_replace(match outcome {
            Ok(()) => ModelHealth::Ready,
            Err(_) => ModelHealth::Down {
                reason: "no room".to_owned(),
            },
        });
        outcome
    }

    async fn stop(&self) -> Result<(), ModelError> {
        self.health.send_replace(ModelHealth::Stopped);
        Ok(())
    }

    async fn health(&self) -> ModelHealth {
        self.health.borrow().clone()
    }

    fn health_updates(&self) -> watch::Receiver<ModelHealth> {
        self.health.subscribe()
    }

    async fn endpoint(&self) -> Option<ModelEndpoint> {
        None
    }

    fn read_screens(&self, _reading: ScreenReading) {}
}

fn profile(name: &str) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        origin: ProfileOrigin::Catalogue {
            model_id: name.to_owned(),
            mmproj_id: None,
        },
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: format!("{name}.gguf"),
        mmproj: None,
        ctx_size: K32,
        local: true,
    }
}

/// Qwen3.5-9B's figures, under `name`.
fn model(name: &str) -> CatalogueModel {
    CatalogueModel {
        profile: ModelProfileId::new(name),
        name: name.to_owned(),
        download_bytes: Bytes::new(0),
        vram_mib: Mib::new(6_861),
        context_bytes_per_token: Bytes::new(17_408),
        card_gib: Gib::new(8),
        strength: ModelStrength::Balanced,
        fits: true,
        fits_disk: true,
    }
}

struct Setup {
    manager: ProfileManager,
    server: Arc<Card>,
    bus: EventBus,
    events: broadcast::Receiver<EventEnvelope>,
}

/// Two models of the built-in catalogue on a card of `card_mib`.
fn setup(how: Launch, choice: ContextSize, card_mib: Option<u32>) -> Setup {
    let server = Card::new(how);
    let store = Arc::new(MockProfileStore::new(
        vec![profile("first"), profile("second")],
        None,
    ));
    let bus = EventBus::new();
    let manager = ProfileManager::new(
        server.clone(),
        store.clone(),
        store.saved(),
        bus.clone(),
        Lang::Fr,
    )
    .unwrap();
    manager.size_context_of(&[model("first"), model("second")]);
    manager.card_memory(card_mib.map(Mib::new));
    manager.follow_context_size(&bus, choice);
    let events = bus.subscribe();
    Setup {
        manager,
        server,
        bus,
        events,
    }
}

fn choose(bus: &EventBus, context_size: ContextSize) {
    bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                context_size,
                ..CoreSettings::default()
            },
        },
    );
}

fn notices(events: &mut broadcast::Receiver<EventEnvelope>) -> Vec<String> {
    std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|envelope| match envelope.event {
            Event::Notice { notice } => Some(notice.text),
            _ => None,
        })
        .collect()
}

/// Waits up to 5 s for `done`.
async fn until(done: impl Fn() -> bool) -> bool {
    for _ in 0..500 {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

/// Long enough for a restart that should not come.
async fn pause() {
    tokio::time::sleep(Duration::from_millis(200)).await;
}

#[tokio::test]
async fn the_active_profile_runs_with_the_size_it_was_launched_with() {
    let s = setup(Launch::Ready, ContextSize::Automatic, Some(12_282));
    s.manager.start().await.unwrap();
    assert_eq!(s.server.sizes(), [K128]);
    assert_eq!(s.manager.active().ctx_size, K128);
    assert_eq!(s.manager.all()[0].ctx_size, K32);
}

#[tokio::test]
async fn a_profile_outside_the_built_in_catalogue_keeps_its_size() {
    let s = setup(Launch::Ready, ContextSize::K256, Some(24_564));
    s.manager.size_context_of(&[]);
    s.manager.start().await.unwrap();
    assert_eq!(s.server.sizes(), [K32]);
}

#[tokio::test]
async fn a_start_that_fails_above_32k_is_asked_once_more_at_32k_with_a_notice() {
    let mut s = setup(Launch::OnlySmall, ContextSize::K128, None);
    s.manager.start().await.unwrap();
    assert_eq!(s.server.sizes(), [K128, K32]);
    assert_eq!(s.manager.active().ctx_size, K32);
    assert!(!s.manager.switching());
    assert_eq!(
        notices(&mut s.events),
        ["Le modèle « first » n'a pas démarré avec un contexte de 128k, je repars à 32k."]
    );
}

#[tokio::test]
async fn a_launch_that_may_fall_back_keeps_the_health_relay_quiet() {
    let s = setup(Launch::OnlySmall, ContextSize::K128, None);
    s.server.open.send_replace(false);
    let manager = s.manager.clone();
    let starting = tokio::spawn(async move { manager.start().await });
    assert!(until(|| s.server.sizes().len() == 1).await);
    assert!(s.manager.switching());
    s.server.open.send_replace(true);
    starting.await.unwrap().unwrap();
    assert!(!s.manager.switching());
}

#[tokio::test]
async fn a_start_that_fails_at_32k_too_is_not_asked_a_third_time() {
    let mut s = setup(Launch::Never, ContextSize::K128, None);
    assert!(s.manager.start().await.is_err());
    pause().await;
    assert_eq!(s.server.sizes(), [K128, K32]);
    assert_eq!(
        notices(&mut s.events),
        ["Le modèle « first » n'a pas pu démarrer."]
    );
    // The health relay reads it late: it must not say the failure again.
    assert!(s.manager.switching());
}

#[tokio::test]
async fn a_cancelled_launch_is_never_asked_again() {
    let mut s = setup(Launch::Cancelled, ContextSize::K128, None);
    assert!(matches!(
        s.manager.start().await,
        Err(ModelError::Cancelled)
    ));
    assert_eq!(s.server.sizes(), [K128]);
    assert_eq!(notices(&mut s.events), Vec::<String>::new());
}

#[tokio::test]
async fn another_size_starts_the_running_server_again_with_it() {
    let s = setup(Launch::Ready, ContextSize::Automatic, None);
    s.manager.start().await.unwrap();
    choose(&s.bus, ContextSize::K128);
    assert!(until(|| s.manager.active().ctx_size == K128).await);
    assert_eq!(s.server.sizes(), [K32, K128]);
}

#[tokio::test]
async fn a_choice_that_gives_the_same_size_starts_nothing() {
    let s = setup(Launch::Ready, ContextSize::Automatic, None);
    s.manager.start().await.unwrap();
    choose(&s.bus, ContextSize::K32);
    pause().await;
    assert_eq!(s.server.sizes(), [K32]);
}

#[tokio::test]
async fn a_size_chosen_while_a_switch_runs_is_launched_after_it() {
    let s = setup(Launch::Ready, ContextSize::K32, None);
    s.manager.start().await.unwrap();
    s.server.open.send_replace(false);
    s.manager
        .select(&ModelProfileId::new("second"))
        .await
        .unwrap();
    assert!(until(|| s.server.sizes().len() == 2).await);
    choose(&s.bus, ContextSize::K128);
    pause().await;
    s.server.open.send_replace(true);
    assert!(until(|| s.manager.active().ctx_size == K128).await);
    assert_eq!(
        *s.server.launches.lock(),
        [
            ("first".to_owned(), K32),
            ("second".to_owned(), K32),
            ("second".to_owned(), K128),
        ]
    );
}

#[tokio::test]
async fn an_installed_model_starts_at_the_size_chosen() {
    let s = setup(Launch::Ready, ContextSize::K128, None);
    s.manager.ready(
        "first",
        jarvis_protocol::ModelPart::Language,
        &["first".to_owned()],
    );
    assert!(until(|| s.manager.active().ctx_size == K128).await);
    assert_eq!(s.server.sizes(), [K128]);
}

#[tokio::test]
async fn choosing_the_running_profile_again_keeps_its_launched_size() {
    let s = setup(Launch::Ready, ContextSize::K128, None);
    s.manager.start().await.unwrap();
    s.manager
        .select(&ModelProfileId::new("first"))
        .await
        .unwrap();
    assert_eq!(s.manager.active().ctx_size, K128);
}

#[tokio::test]
async fn a_size_chosen_during_an_answer_is_launched_after_it() {
    let s = setup(Launch::Ready, ContextSize::K32, None);
    s.manager.start().await.unwrap();
    let turn = TurnId::new("turn");
    s.bus.publish(
        Some(turn.clone()),
        Event::TurnStarted {
            input: UserInput::Text {
                text: "passe le contexte à 128k".to_owned(),
                attachments: None,
            },
        },
    );
    choose(&s.bus, ContextSize::K128);
    pause().await;
    assert_eq!(s.server.sizes(), [K32]);
    s.bus.publish(
        Some(turn),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    assert!(until(|| s.manager.active().ctx_size == K128).await);
}

#[tokio::test]
async fn a_size_chosen_during_the_first_load_does_not_cancel_it() {
    let s = setup(Launch::Ready, ContextSize::K32, None);
    s.server.open.send_replace(false);
    let manager = s.manager.clone();
    let starting = tokio::spawn(async move { manager.start().await });
    assert!(until(|| s.server.sizes().len() == 1).await);
    choose(&s.bus, ContextSize::K128);
    pause().await;
    assert_eq!(s.server.sizes(), [K32]);
    s.server.open.send_replace(true);
    starting.await.unwrap().unwrap();
    assert!(until(|| s.manager.active().ctx_size == K128).await);
    assert_eq!(s.server.sizes(), [K32, K128]);
}

#[tokio::test]
async fn after_a_fall_back_32k_reloads_nothing_and_128k_is_tried_again() {
    let s = setup(Launch::OnlySmall, ContextSize::K128, None);
    s.manager.start().await.unwrap();
    choose(&s.bus, ContextSize::K32);
    pause().await;
    assert_eq!(s.server.sizes(), [K128, K32]);
    choose(&s.bus, ContextSize::K128);
    assert!(until(|| s.server.sizes() == [K128, K32, K128, K32]).await);
}

#[tokio::test]
async fn a_cancelled_switch_starts_no_other_server() {
    let mut s = setup(Launch::Ready, ContextSize::K32, None);
    s.manager.start().await.unwrap();
    *s.server.how.lock() = Launch::Cancelled;
    s.manager
        .select(&ModelProfileId::new("second"))
        .await
        .unwrap();
    pause().await;
    assert_eq!(s.server.sizes(), [K32, K32]);
    assert_eq!(notices(&mut s.events), Vec::<String>::new());
}

#[tokio::test]
async fn a_size_chosen_during_a_models_move_starts_nothing() {
    let s = setup(Launch::Ready, ContextSize::K32, None);
    let gate = Arc::new(ModelsMoveGate::new());
    s.manager.guard_moves(Arc::clone(&gate));
    s.manager.start().await.unwrap();
    assert!(gate.begin());
    choose(&s.bus, ContextSize::K128);
    pause().await;
    assert_eq!(s.server.sizes(), [K32]);
    // The move given up, the size chosen meanwhile is launched.
    gate.end();
    s.bus.publish(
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
    assert!(until(|| s.manager.active().ctx_size == K128).await);
}

#[tokio::test]
async fn choosing_a_size_by_hand_tries_again_the_one_automatic_fell_back_from() {
    let s = setup(Launch::OnlySmall, ContextSize::Automatic, Some(12_282));
    s.manager.start().await.unwrap();
    assert_eq!(s.server.sizes(), [K128, K32]);
    choose(&s.bus, ContextSize::K128);
    assert!(until(|| s.server.sizes() == [K128, K32, K128, K32]).await);
}

/// Refuses every restart, as the orchestrator does during an answer, and
/// records the ended answer given with each.
#[derive(Debug, Default)]
struct Busy(Mutex<Vec<Option<TurnId>>>);

#[async_trait]
impl BetweenAnswers for Busy {
    async fn between_answers(&self, ended: Option<TurnId>, _restart: Box<dyn FnOnce() + Send>) {
        self.0.lock().push(ended);
    }
}

#[tokio::test]
async fn a_restart_refused_between_answers_starts_nothing() {
    let s = setup(Launch::Ready, ContextSize::K32, None);
    let busy = Arc::new(Busy::default());
    s.manager
        .restart_between_answers(Arc::<Busy>::downgrade(&busy));
    s.manager.start().await.unwrap();
    choose(&s.bus, ContextSize::K128);
    assert!(until(|| busy.0.lock().len() == 1).await);
    pause().await;
    assert_eq!(s.server.sizes(), [K32]);
    // The end of an answer whose start was missed asks again, and names it.
    let turn = TurnId::new("turn");
    s.bus.publish(
        Some(turn.clone()),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    assert!(until(|| busy.0.lock().len() == 2).await);
    assert_eq!(*busy.0.lock(), [None, Some(turn)]);
}
