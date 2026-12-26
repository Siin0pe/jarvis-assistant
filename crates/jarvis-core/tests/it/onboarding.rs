//! The first-launch journey at the level of its commands
//! (ADR-0072): a first launch, a launch after a close in the middle, a
//! journey that is over and never comes back, a relaunch, a store that
//! fails, and the end that wakes Jarvis. With a fake host and the
//! protocol's in-memory settings store.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use async_trait::async_trait;
use jarvis_core::{EventBus, Onboarding, OnboardingHost};
use jarvis_protocol::mock::MockSettingsStore;
use jarvis_protocol::{
    CatalogueModel, CatalogueTier, Command, CommandError, CommandOutcome, CpuProbe, Event,
    GpuProbe, GpuSample, GraphicsCard, Hardware, ModelProfileId, ModelStrength, OnboardingProgress,
    OnboardingState, OnboardingStep as Step,
};
use tokio::sync::broadcast;

/// The card the core reads once, at start.
struct FakeGpu(Option<GraphicsCard>);

impl FakeGpu {
    fn with(card: GraphicsCard) -> Self {
        Self(Some(card))
    }
}

#[async_trait]
impl GpuProbe for FakeGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }

    async fn card(&self) -> Option<GraphicsCard> {
        self.0.clone()
    }
}

/// A system that gives nothing of its processor or memory.
struct NoCpu;

#[async_trait]
impl CpuProbe for NoCpu {
    async fn sample(&self) -> Option<f32> {
        None
    }

    async fn hardware(&self) -> Hardware {
        Hardware::default()
    }
}

/// A machine whose answers the test sets.
#[derive(Default)]
struct FakeHost {
    profile_chosen: AtomicBool,
    models_ready: AtomicBool,
    downloads: AtomicU32,
}

impl OnboardingHost for FakeHost {
    fn profile_chosen(&self) -> bool {
        self.profile_chosen.load(Ordering::SeqCst)
    }

    fn active_profile(&self) -> Option<ModelProfileId> {
        None
    }

    fn models_ready(&self) -> bool {
        self.models_ready.load(Ordering::SeqCst)
    }

    fn models_wanted(&self) {
        self.downloads.fetch_add(1, Ordering::SeqCst);
    }
}

struct Setup {
    journey: Onboarding,
    store: Arc<MockSettingsStore>,
    host: Arc<FakeHost>,
    events: broadcast::Receiver<jarvis_protocol::EventEnvelope>,
}

/// A journey that finds `stored` in `config.toml`.
fn setup(stored: Option<OnboardingProgress>) -> Setup {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let store = Arc::new(MockSettingsStore::new(true));
    // The catalogue's tiers, as `jarvis-models` reads them from
    // `models.lock`; its test holds these numbers.
    let tiers = [
        ("4gb", 4),
        ("8gb", 8),
        ("12gb", 12),
        ("16gb", 16),
        ("32gb", 32),
    ]
    .into_iter()
    .map(|(name, size_gib)| CatalogueTier {
        profile: ModelProfileId::new(name),
        size_gib: jarvis_protocol::Gib::new(size_gib),
    })
    .collect();
    let models = [
        ("4gb", "Qwen3.5-4B", ModelStrength::ToolUse),
        ("8gb", "Qwen3.5-9B", ModelStrength::Balanced),
        ("12gb", "Qwen3.5-9B", ModelStrength::Precision),
        ("16gb", "Qwen3.8-27B", ModelStrength::LargeDense),
        ("32gb", "Qwen4-35B-A3B", ModelStrength::MostCapable),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, model, strength))| CatalogueModel {
        profile: ModelProfileId::new(name),
        name: model.to_owned(),
        download_bytes: jarvis_protocol::Bytes::new(1_000 * (u64::try_from(index).unwrap() + 1)),
        vram_mib: jarvis_protocol::Mib::new(1_000),
        context_bytes_per_token: jarvis_protocol::Bytes::new(17_408),
        card_gib: jarvis_protocol::Gib::new(4 * (u32::try_from(index).unwrap() + 1)),
        strength,
        fits: true,
        fits_disk: true,
    })
    .collect();
    let journey = Onboarding::new(bus, store.clone(), stored, tiers, models);
    let host = Arc::new(FakeHost::default());
    journey.set_host(host.clone());
    Setup {
        journey,
        store,
        host,
        events,
    }
}

async fn run(journey: &Onboarding, command: Command) -> Result<OnboardingState, CommandError> {
    match journey.try_handle(command).await.expect("its command") {
        CommandOutcome::Onboarding { onboarding } => Ok(onboarding),
        CommandOutcome::Rejected { error } => Err(error),
        other => panic!("{other:?}"),
    }
}

async fn go(journey: &Onboarding, step: Step) -> Result<OnboardingState, CommandError> {
    run(journey, Command::OnboardingGo { step }).await
}

/// Walks the journey up to `step`, the model chosen.
async fn walk_to(s: &Setup, step: Step) {
    s.host.profile_chosen.store(true, Ordering::SeqCst);
    for next in Step::ALL.into_iter().skip(1) {
        go(&s.journey, next).await.unwrap();
        if next == step {
            return;
        }
    }
}

fn reason(error: &CommandError) -> (Step, &str) {
    match error {
        CommandError::OnboardingRefused { step, reason } => (*step, reason),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_first_launch_opens_on_the_folder_step_and_writes_nothing() {
    let s = setup(None);

    let state = run(&s.journey, Command::OnboardingGet).await.unwrap();

    assert_eq!(state.step, Step::Folder);
    assert!(state.open && !state.relaunched);
    assert_eq!(state.steps, Step::ALL.to_vec());
    // The model step's catalogue, and no choice of the user's yet.
    assert_eq!(state.models.len(), 5);
    assert_eq!(state.models[0].name, "Qwen3.5-4B");
    assert!(state.models.iter().all(|model| model.fits));
    assert!(!state.profile_chosen);
    assert_eq!(s.store.onboarding(), None);
    assert_eq!(s.store.saves(), 0);
}

#[tokio::test]
async fn the_state_says_which_models_fit_the_card_and_whether_a_profile_was_chosen() {
    let s = setup(None);
    let card = jarvis_protocol::GraphicsCard {
        backend: jarvis_protocol::GpuBackend::Cuda,
        name: Some("NVIDIA GeForce RTX 5080".to_owned()),
        vram_total_mib: Some(jarvis_protocol::Mib::new(16_303)),
        vram_free_mib: Some(jarvis_protocol::Mib::new(14_100)),
        driver_version: Some("580.65.06".to_owned()),
    };
    s.journey.detect_machine(&FakeGpu::with(card), &NoCpu).await;

    let state = run(&s.journey, Command::OnboardingGet).await.unwrap();
    let fits: Vec<_> = state
        .models
        .iter()
        .map(|model| (model.profile.as_str().to_owned(), model.fits))
        .collect();
    assert_eq!(
        fits,
        [
            ("4gb".to_owned(), true),
            ("8gb".to_owned(), true),
            ("12gb".to_owned(), true),
            ("16gb".to_owned(), true),
            ("32gb".to_owned(), false),
        ]
    );
    assert!(!state.profile_chosen);

    // A choice recorded by `profile.select` reaches the journey's state.
    s.host.profile_chosen.store(true, Ordering::SeqCst);
    assert!(s.journey.state().profile_chosen);
}

#[tokio::test]
async fn the_state_is_published_at_the_start_and_at_each_move() {
    let mut s = setup(None);
    let first = s.events.recv().await.unwrap().event;
    assert!(
        matches!(&first, Event::OnboardingState { state } if state.step == Step::Folder && state.open),
        "{first:?}"
    );

    go(&s.journey, Step::Welcome).await.unwrap();

    let moved = s.events.recv().await.unwrap().event;
    assert!(
        matches!(&moved, Event::OnboardingState { state } if state.step == Step::Welcome),
        "{moved:?}"
    );
}

#[tokio::test]
async fn a_move_is_recorded_before_it_is_answered() {
    let s = setup(None);

    go(&s.journey, Step::Welcome).await.unwrap();

    assert_eq!(
        s.store.onboarding(),
        Some(OnboardingProgress::Step(Step::Welcome))
    );
}

#[tokio::test]
async fn the_steps_go_forward_one_at_a_time_and_back_at_any_time() {
    let s = setup(None);
    s.host.profile_chosen.store(true, Ordering::SeqCst);

    let jump = go(&s.journey, Step::Model).await.unwrap_err();
    assert_eq!(reason(&jump).0, Step::Model);
    assert!(reason(&jump).1.contains("skipped"), "{jump:?}");
    assert_eq!(s.store.saves(), 0, "a refused move wrote");

    go(&s.journey, Step::Welcome).await.unwrap();
    go(&s.journey, Step::Machine).await.unwrap();
    go(&s.journey, Step::Model).await.unwrap();
    // Back to any earlier step, even the first.
    assert_eq!(
        go(&s.journey, Step::Welcome).await.unwrap().step,
        Step::Welcome
    );
    assert_eq!(
        go(&s.journey, Step::Machine).await.unwrap().step,
        Step::Machine
    );
}

#[tokio::test]
async fn going_back_does_not_forget_the_furthest_step_reached() {
    let s = setup(None);
    walk_to(&s, Step::Voice).await;

    go(&s.journey, Step::Machine).await.unwrap();

    assert_eq!(
        s.store.onboarding(),
        Some(OnboardingProgress::Step(Step::Voice))
    );
}

#[tokio::test]
async fn the_model_step_is_not_left_until_a_profile_is_written() {
    let s = setup(None);
    go(&s.journey, Step::Welcome).await.unwrap();
    go(&s.journey, Step::Machine).await.unwrap();
    go(&s.journey, Step::Model).await.unwrap();

    let refused = go(&s.journey, Step::Voice).await.unwrap_err();

    assert_eq!(reason(&refused).0, Step::Voice);
    assert!(reason(&refused).1.contains("profile"), "{refused:?}");
    assert_eq!(s.journey.state().step, Step::Model);

    s.host.profile_chosen.store(true, Ordering::SeqCst);
    assert_eq!(go(&s.journey, Step::Voice).await.unwrap().step, Step::Voice);
}

#[tokio::test]
async fn the_downloads_start_once_the_folder_step_is_left_and_the_language_once_the_model_is() {
    let s = setup(None);
    s.host.profile_chosen.store(true, Ordering::SeqCst);
    assert!(!s.journey.language_model_wanted());
    assert!(!s.journey.downloads_allowed());
    assert_eq!(s.host.downloads.load(Ordering::SeqCst), 0);

    // Leaving the folder step lets the listening and voice models download.
    go(&s.journey, Step::Welcome).await.unwrap();
    assert!(s.journey.downloads_allowed());
    assert_eq!(s.host.downloads.load(Ordering::SeqCst), 1);
    assert!(!s.journey.language_model_wanted());

    go(&s.journey, Step::Machine).await.unwrap();
    go(&s.journey, Step::Model).await.unwrap();
    assert_eq!(s.host.downloads.load(Ordering::SeqCst), 1);
    assert!(!s.journey.language_model_wanted());

    go(&s.journey, Step::Voice).await.unwrap();

    assert!(s.journey.language_model_wanted());
    assert_eq!(s.host.downloads.load(Ordering::SeqCst), 2);
    // Not again at the next steps, nor after a step back and forth.
    go(&s.journey, Step::Microphone).await.unwrap();
    go(&s.journey, Step::Model).await.unwrap();
    go(&s.journey, Step::Voice).await.unwrap();
    assert_eq!(s.host.downloads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_microphone_step_may_be_passed_and_the_download_step_may_not() {
    let s = setup(None);
    walk_to(&s, Step::Microphone).await;

    go(&s.journey, Step::Download).await.unwrap();

    let refused = go(&s.journey, Step::Ready).await.unwrap_err();
    assert_eq!(reason(&refused).0, Step::Ready);
    s.host.models_ready.store(true, Ordering::SeqCst);
    assert_eq!(go(&s.journey, Step::Ready).await.unwrap().step, Step::Ready);
}

#[tokio::test]
async fn the_journey_ends_from_its_last_step_with_the_models_ready_and_writes_done() {
    let s = setup(None);
    walk_to(&s, Step::Download).await;
    s.host.models_ready.store(true, Ordering::SeqCst);

    // Not from a step that is not the last.
    let early = run(&s.journey, Command::OnboardingFinish)
        .await
        .unwrap_err();
    assert_eq!(reason(&early).0, Step::Download);
    go(&s.journey, Step::Ready).await.unwrap();
    s.host.models_ready.store(false, Ordering::SeqCst);
    // Nor before the models are ready.
    assert!(run(&s.journey, Command::OnboardingFinish).await.is_err());
    assert_eq!(
        s.store.onboarding(),
        Some(OnboardingProgress::Step(Step::Ready))
    );

    s.host.models_ready.store(true, Ordering::SeqCst);
    let done = run(&s.journey, Command::OnboardingFinish).await.unwrap();

    assert!(!done.open);
    assert_eq!(s.store.onboarding(), Some(OnboardingProgress::Done));
}

/// Jarvis wakes when the journey closes: at once when it is over, at its
/// end otherwise.
#[tokio::test]
async fn the_journey_is_closed_once_it_ends_or_at_once_when_it_is_over() {
    let over = setup(Some(OnboardingProgress::Done));
    tokio::time::timeout(std::time::Duration::from_secs(1), over.journey.closed())
        .await
        .expect("a journey that is over is closed");

    let s = setup(Some(OnboardingProgress::Step(Step::Ready)));
    s.host.models_ready.store(true, Ordering::SeqCst);
    let open = tokio::time::timeout(std::time::Duration::from_millis(50), s.journey.closed()).await;
    assert!(open.is_err(), "an open journey is not closed");

    let closed = s.journey.closed();
    let (finished, ()) = tokio::join!(run(&s.journey, Command::OnboardingFinish), async {
        tokio::time::timeout(std::time::Duration::from_secs(1), closed)
            .await
            .expect("the end of the journey closes it");
    });
    assert!(!finished.unwrap().open);
}

#[tokio::test]
async fn a_journey_left_in_the_middle_opens_again_where_it_stopped() {
    let s = setup(None);
    walk_to(&s, Step::Microphone).await;
    let written = s.store.onboarding();
    assert_eq!(written, Some(OnboardingProgress::Step(Step::Microphone)));

    // Jarvis quit, started again: the key is what the next launch reads.
    let next = setup(written);

    let state = next.journey.state();
    assert_eq!((state.step, state.open), (Step::Microphone, true));
    assert!(next.journey.language_model_wanted(), "the download resumes");
    assert_eq!(next.store.onboarding(), None, "reading wrote nothing");
}

#[tokio::test]
async fn a_journey_that_is_over_never_opens_by_itself_nor_accepts_a_move() {
    let s = setup(Some(OnboardingProgress::Done));

    let state = run(&s.journey, Command::OnboardingGet).await.unwrap();

    assert!(!state.open);
    assert!(s.journey.language_model_wanted());
    for command in [
        Command::OnboardingGo {
            step: Step::Machine,
        },
        Command::OnboardingFinish,
    ] {
        let refused = run(&s.journey, command).await.unwrap_err();
        assert!(reason(&refused).1.contains("not open"), "{refused:?}");
    }
    assert_eq!(s.store.saves(), 0);
}

#[tokio::test]
async fn a_relaunch_opens_at_the_start_writes_nothing_and_ends_from_any_step() {
    let s = setup(Some(OnboardingProgress::Done));

    let opened = run(&s.journey, Command::OnboardingRestart).await.unwrap();
    assert_eq!(
        (opened.step, opened.open, opened.relaunched),
        (Step::Folder, true, true)
    );
    go(&s.journey, Step::Welcome).await.unwrap();
    // Asked again while open: accepted, ignored.
    let again = run(&s.journey, Command::OnboardingRestart).await.unwrap();
    assert_eq!((again.step, again.relaunched), (Step::Welcome, true));

    let ended = run(&s.journey, Command::OnboardingFinish).await.unwrap();

    assert!(!ended.open && !ended.relaunched);
    assert_eq!(s.store.saves(), 0, "a relaunch is held in memory");
    assert_eq!(s.store.onboarding(), None);
    // Closing Jarvis in the middle of a relaunch forgets it: the file still
    // says done, and the next launch does not take the user through it.
    assert!(!setup(Some(OnboardingProgress::Done)).journey.state().open);
}

#[tokio::test]
async fn a_store_that_fails_refuses_the_move_and_changes_nothing() {
    let s = setup(None);
    s.store.fail_save(true);

    let refused = go(&s.journey, Step::Welcome).await.unwrap_err();

    assert_eq!(reason(&refused).0, Step::Welcome);
    assert!(reason(&refused).1.contains("saved"), "{refused:?}");
    assert_eq!(s.journey.state().step, Step::Folder);
    s.store.fail_save(false);
    assert_eq!(
        go(&s.journey, Step::Welcome).await.unwrap().step,
        Step::Welcome
    );
}

#[tokio::test]
async fn a_command_that_is_not_the_journeys_is_given_back() {
    let s = setup(None);
    assert!(s.journey.try_handle(Command::Status).await.is_err());
}
