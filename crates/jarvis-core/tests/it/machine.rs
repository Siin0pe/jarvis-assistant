//! The machine step of the first-launch journey (ADR-0072): what
//! the core finds of the graphics card, whether its driver can run the CUDA
//! build, and the catalogue tier it proposes. A fake NVML answers for the
//! representative cards: none, 6 GB, 16 GB (an RTX 5080), 32 GB, and a
//! driver older than 580. A fake system answers for the processor and the
//! memory.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{EventBus, Onboarding};
use jarvis_protocol::mock::MockSettingsStore;
use jarvis_protocol::{
    CatalogueTier, Command, CommandOutcome, CpuProbe, Event, GpuProbe, GpuSample, GraphicsCard,
    Hardware, MachineState, ModelProfileId, OnboardingState, Processor,
};
use tokio::sync::broadcast;

/// NVML as a card of the test reports it; no card when `card` is `None`.
struct FakeNvml(Option<GraphicsCard>);

impl FakeNvml {
    fn with(vram_total_mib: u32, driver_version: &str) -> Self {
        Self(Some(GraphicsCard {
            backend: jarvis_protocol::GpuBackend::Cuda,
            name: Some("NVIDIA GeForce RTX 5080".to_owned()),
            vram_total_mib: Some(jarvis_protocol::Mib::new(vram_total_mib)),
            vram_free_mib: Some(jarvis_protocol::Mib::new(vram_total_mib - 1_024)),
            driver_version: Some(driver_version.to_owned()),
        }))
    }

    fn absent() -> Self {
        Self(None)
    }
}

#[async_trait]
impl GpuProbe for FakeNvml {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }

    async fn card(&self) -> Option<GraphicsCard> {
        self.0.clone()
    }
}

/// The system as the test sets it: its processor and memory.
#[derive(Default)]
struct FakeSystem(Hardware);

impl FakeSystem {
    fn ryzen() -> Self {
        Self(Hardware {
            processor: Some(Processor {
                name: Some("AMD Ryzen 9 9950X 16-Core Processor".to_owned()),
                cores: Some(16),
                threads: Some(32),
                avx2: Some(true),
            }),
            memory_total_mib: Some(jarvis_protocol::Mib::new(65_536)),
        })
    }
}

#[async_trait]
impl CpuProbe for FakeSystem {
    async fn sample(&self) -> Option<f32> {
        None
    }

    async fn hardware(&self) -> Hardware {
        self.0.clone()
    }
}

/// The catalogue's tiers, as `jarvis-models` reads them from `models.lock`:
/// the size of the card each is for (ADR-0071), its own test holding these
/// numbers.
fn tiers() -> Vec<CatalogueTier> {
    [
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
    .collect()
}

fn journey() -> (
    Onboarding,
    broadcast::Receiver<jarvis_protocol::EventEnvelope>,
) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let store = Arc::new(MockSettingsStore::new(true));
    let journey = Onboarding::new(bus, store, None, tiers(), Vec::new());
    (journey, events)
}

/// Reads `onboarding.get`'s state.
async fn state(journey: &Onboarding) -> OnboardingState {
    match journey.try_handle(Command::OnboardingGet).await.unwrap() {
        CommandOutcome::Onboarding { onboarding } => onboarding,
        other => panic!("{other:?}"),
    }
}

/// The machine after `gpu` was read.
async fn machine_of(gpu: &FakeNvml) -> MachineState {
    let (journey, _events) = journey();
    journey.detect_machine(gpu, &FakeSystem::default()).await;
    state(&journey).await.machine.expect("the machine was read")
}

#[tokio::test]
async fn the_command_reports_the_card_and_the_tier_it_proposes() {
    let (journey, _events) = journey();
    // Nothing read yet: the state says so rather than inventing a machine.
    assert_eq!(state(&journey).await.machine, None);

    journey
        .detect_machine(&FakeNvml::with(16_303, "580.65.06"), &FakeSystem::ryzen())
        .await;

    let machine = state(&journey).await.machine.expect("the machine was read");
    let card = machine.card.clone().expect("an RTX 5080");
    assert_eq!(card.name.as_deref(), Some("NVIDIA GeForce RTX 5080"));
    assert_eq!(card.vram_total_mib, Some(jarvis_protocol::Mib::new(16_303)));
    assert_eq!(card.vram_free_mib, Some(jarvis_protocol::Mib::new(15_279)));
    assert_eq!(card.driver_version.as_deref(), Some("580.65.06"));
    let processor = machine.processor.clone().expect("a Ryzen 9");
    assert_eq!(
        processor.name.as_deref(),
        Some("AMD Ryzen 9 9950X 16-Core Processor")
    );
    assert_eq!(processor.cores, Some(16));
    assert_eq!(processor.threads, Some(32));
    assert_eq!(
        machine.memory_total_mib,
        Some(jarvis_protocol::Mib::new(65_536))
    );
    assert_eq!(machine.driver_minimum, 580);
    assert!(!machine.driver_too_old);
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
    assert!(!machine.below_smallest_tier);
    assert_eq!(
        machine.recommended_recognition,
        jarvis_protocol::RecognitionModel::Medium
    );
}

#[tokio::test]
async fn the_reading_publishes_the_journeys_state_again() {
    let (journey, mut events) = journey();
    // The first state, published by `new`, has no machine.
    let first = until_machine(&mut events).await;
    assert_eq!(first.machine, None);

    journey
        .detect_machine(&FakeNvml::with(32_760, "580.65.06"), &FakeSystem::default())
        .await;

    let second = until_machine(&mut events).await;
    assert_eq!(
        second.machine.and_then(|machine| machine.proposed_profile),
        Some(ModelProfileId::new("32gb"))
    );
}

/// The next `onboarding.state` the bus publishes.
async fn until_machine(
    events: &mut broadcast::Receiver<jarvis_protocol::EventEnvelope>,
) -> OnboardingState {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::OnboardingState { state } = events.recv().await.unwrap().event {
                return state;
            }
        }
    })
    .await
    .expect("onboarding.state never came")
}

#[tokio::test]
async fn a_machine_without_an_nvidia_card_proposes_the_smallest_tier() {
    let machine = machine_of(&FakeNvml::absent()).await;

    assert_eq!(machine.card, None);
    assert!(!machine.driver_too_old);
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("4gb")));
    assert!(!machine.below_smallest_tier);
}

#[tokio::test]
async fn a_six_gigabyte_card_gets_the_four_gigabyte_tier() {
    let machine = machine_of(&FakeNvml::with(6_144, "580.65.06")).await;

    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("4gb")));
    assert!(!machine.below_smallest_tier);
}

#[tokio::test]
async fn an_rtx_5080_gets_the_sixteen_gigabyte_tier() {
    let machine = machine_of(&FakeNvml::with(16_303, "580.65.06")).await;

    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
    assert!(!machine.below_smallest_tier);
}

#[tokio::test]
async fn a_thirty_two_gigabyte_card_gets_the_thirty_two_gigabyte_tier() {
    let machine = machine_of(&FakeNvml::with(32_760, "580.65.06")).await;

    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("32gb")));
    assert!(!machine.below_smallest_tier);
}

#[tokio::test]
async fn a_driver_older_than_the_cuda_build_is_flagged_with_its_minimum() {
    let machine = machine_of(&FakeNvml::with(16_303, "570.86")).await;

    assert!(machine.driver_too_old);
    assert_eq!(machine.driver_minimum, 580);
    // The card's tier is still proposed: updating the driver is what it
    // needs, not a smaller model.
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
}

#[tokio::test]
async fn a_system_that_gives_nothing_of_its_processor_or_memory_shows_none() {
    let machine = machine_of(&FakeNvml::with(16_303, "580.65.06")).await;

    // Unknown, never a zero the HUD would show.
    assert_eq!(machine.processor, None);
    assert_eq!(machine.memory_total_mib, None);
    // The card is read all the same.
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
}
