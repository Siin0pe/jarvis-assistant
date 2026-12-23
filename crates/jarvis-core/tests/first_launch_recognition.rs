//! A first launch preselects the recognition model recommended for the
//! processor (ADR-0114): the journey says when, the orchestrator puts it in
//! the settings as `settings.update` would.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;

use async_trait::async_trait;
use fakes::FakeTools;
use jarvis_core::{EventBus, Onboarding};
use jarvis_protocol::mock::MockSettingsStore;
use jarvis_protocol::{
    CpuProbe, GpuProbe, GpuSample, GraphicsCard, Hardware, OnboardingProgress, OnboardingStep,
    Processor, RecognitionModel,
};
use support::setup;

/// No card: the recognition model follows the processor alone.
struct NoCard;

#[async_trait]
impl GpuProbe for NoCard {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }

    async fn card(&self) -> Option<GraphicsCard> {
        None
    }
}

/// A processor that runs AVX2, or not.
struct System(Option<bool>);

#[async_trait]
impl CpuProbe for System {
    async fn sample(&self) -> Option<f32> {
        None
    }

    async fn hardware(&self) -> Hardware {
        Hardware {
            processor: Some(Processor {
                name: None,
                cores: Some(4),
                threads: Some(8),
                avx2: self.0,
            }),
            memory_total_mib: None,
        }
    }
}

/// The journey as `config.toml` left it (`stored`).
fn journey(stored: Option<OnboardingProgress>) -> Onboarding {
    let store = Arc::new(MockSettingsStore::new(true));
    Onboarding::new(EventBus::new(), store, stored, Vec::new(), Vec::new())
}

#[tokio::test]
async fn a_first_launch_on_a_processor_with_avx2_preselects_the_medium_model() {
    let first = journey(None);
    // Nothing is preselected before the machine is read.
    assert_eq!(first.first_launch_recognition(), None);
    first.detect_machine(&NoCard, &System(Some(true))).await;
    assert_eq!(
        first.first_launch_recognition(),
        Some(RecognitionModel::Medium)
    );

    let old = journey(None);
    old.detect_machine(&NoCard, &System(Some(false))).await;
    assert_eq!(
        old.first_launch_recognition(),
        Some(RecognitionModel::Light)
    );
}

#[tokio::test]
async fn a_journey_already_begun_or_ended_keeps_the_users_model() {
    for stored in [
        OnboardingProgress::Step(OnboardingStep::Microphone),
        OnboardingProgress::Done,
    ] {
        let journey = journey(Some(stored));
        journey.detect_machine(&NoCard, &System(Some(true))).await;
        assert_eq!(journey.first_launch_recognition(), None, "{stored:?}");
    }
}

#[tokio::test]
async fn the_preselection_changes_the_recognition_model_alone_and_only_once() {
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    let before = s.orchestrator.settings();
    assert_eq!(before.recognition_model, RecognitionModel::Light);

    s.orchestrator
        .preselect_recognition(RecognitionModel::Medium)
        .await;
    let after = s.orchestrator.settings();
    assert_eq!(after.recognition_model, RecognitionModel::Medium);
    assert_eq!(
        jarvis_protocol::CoreSettings {
            recognition_model: before.recognition_model,
            revision: before.revision,
            ..after.clone()
        },
        before,
        "nothing else changed"
    );

    // Already held: no new revision.
    s.orchestrator
        .preselect_recognition(RecognitionModel::Medium)
        .await;
    assert_eq!(s.orchestrator.settings().revision, after.revision);
}
