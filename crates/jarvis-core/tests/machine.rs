//! The machine step of the first-launch journey (JAR-262, ADR-0072): what
//! the core finds of the graphics card, whether its driver can run the CUDA
//! build, and the catalogue tier it proposes. A fake NVML answers for the
//! cards the human named: none, 6 GB, 16 GB (an RTX 5080), 32 GB, and a
//! driver older than 580.

#![allow(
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
    CatalogueTier, Command, CommandOutcome, Event, GpuProbe, GpuSample, MachineState,
    ModelProfileId, NvidiaCard, OnboardingState,
};
use tokio::sync::broadcast;

/// NVML as a card of the test reports it; no card when `card` is `None`.
struct FakeNvml(Option<NvidiaCard>);

impl FakeNvml {
    fn with(vram_total_mib: u32, driver_version: &str) -> Self {
        Self(Some(NvidiaCard {
            name: Some("NVIDIA GeForce RTX 5080".to_owned()),
            vram_total_mib: Some(vram_total_mib),
            vram_free_mib: Some(vram_total_mib - 1_024),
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

    async fn card(&self) -> Option<NvidiaCard> {
        self.0.clone()
    }
}

/// The catalogue's tiers, as `jarvis-models` reads them from `models.lock`:
/// the model's video memory at 32k with vision (ADR-0071), its own test
/// holding these numbers.
fn tiers() -> Vec<CatalogueTier> {
    [
        ("4gb", 4_301),
        ("8gb", 6_861),
        ("12gb", 10_036),
        ("16gb", 14_848),
        ("32gb", 21_709),
    ]
    .into_iter()
    .map(|(name, vram_mib)| CatalogueTier {
        profile: ModelProfileId::new(name),
        vram_mib,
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
    let journey = Onboarding::new(bus, store, None, tiers());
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
    journey.detect_machine(gpu).await;
    state(&journey).await.machine.expect("the machine was read")
}

#[tokio::test]
async fn the_command_reports_the_card_and_the_tier_it_proposes() {
    let (journey, _events) = journey();
    // Nothing read yet: the state says so rather than inventing a machine.
    assert_eq!(state(&journey).await.machine, None);

    journey
        .detect_machine(&FakeNvml::with(16_303, "580.65.06"))
        .await;

    let machine = state(&journey).await.machine.expect("the machine was read");
    let card = machine.card.clone().expect("an RTX 5080");
    assert_eq!(card.name.as_deref(), Some("NVIDIA GeForce RTX 5080"));
    assert_eq!(card.vram_total_mib, Some(16_303));
    assert_eq!(card.vram_free_mib, Some(15_279));
    assert_eq!(card.driver_version.as_deref(), Some("580.65.06"));
    assert_eq!(machine.driver_minimum, 580);
    assert!(!machine.driver_too_old);
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
    assert!(!machine.below_smallest_tier);
}

#[tokio::test]
async fn the_reading_publishes_the_journeys_state_again() {
    let (journey, mut events) = journey();
    // The first state, published by `new`, has no machine.
    let first = until_machine(&mut events).await;
    assert_eq!(first.machine, None);

    journey
        .detect_machine(&FakeNvml::with(32_760, "580.65.06"))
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
