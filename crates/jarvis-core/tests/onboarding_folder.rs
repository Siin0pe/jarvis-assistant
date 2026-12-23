//! Choosing the models folder on the first launch (ADR-0129): the state
//! carries the folder, its disk's free space and the space needed, and
//! `onboarding.models_folder` records a checked choice before any download.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_core::{EventBus, Onboarding, OnboardingHost};
use jarvis_protocol::mock::MockSettingsStore;
use jarvis_protocol::{
    CatalogueModel, CatalogueTier, Command, CommandOutcome, CpuProbe, GpuProbe, GpuSample,
    Hardware, ModelProfileId, ModelStrength, ModelsFolderPlace, ModelsFolderProblem,
    ModelsLocation, NvidiaCard,
};

struct FakeGpu(NvidiaCard);

#[async_trait]
impl GpuProbe for FakeGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }

    async fn card(&self) -> Option<NvidiaCard> {
        Some(self.0.clone())
    }
}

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

struct Host;

impl OnboardingHost for Host {
    fn profile_chosen(&self) -> bool {
        false
    }

    fn active_profile(&self) -> Option<ModelProfileId> {
        None
    }

    fn models_ready(&self) -> bool {
        false
    }

    fn models_wanted(&self) {}
}

struct FakeLocation {
    status: ModelsFolderPlace,
    choice: ModelsFolderPlace,
}

impl ModelsLocation for FakeLocation {
    fn status(&self) -> ModelsFolderPlace {
        self.status.clone()
    }

    fn choose(
        &self,
        _choice: &str,
        _needed_bytes: u64,
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem> {
        Ok(self.choice.clone())
    }
}

fn journey() -> Onboarding {
    let tiers = vec![CatalogueTier {
        profile: ModelProfileId::new("16gb"),
        size_gib: jarvis_protocol::Gib::new(16),
    }];
    let model = CatalogueModel {
        profile: ModelProfileId::new("16gb"),
        name: "Qwen3.8-27B".to_owned(),
        download_bytes: jarvis_protocol::Bytes::new(4_000),
        vram_mib: jarvis_protocol::Mib::new(14_848),
        card_gib: jarvis_protocol::Gib::new(16),
        strength: ModelStrength::LargeDense,
        fits: true,
    };
    let onboarding = Onboarding::new(
        EventBus::new(),
        Arc::new(MockSettingsStore::new(true)),
        None,
        tiers,
        vec![model],
    );
    onboarding.set_host(Arc::new(Host));
    onboarding
}

#[tokio::test]
async fn the_folder_step_shows_the_folder_and_records_a_new_one() {
    let onboarding = journey();
    let card = NvidiaCard {
        name: Some("NVIDIA GeForce RTX 5080".to_owned()),
        vram_total_mib: Some(jarvis_protocol::Mib::new(16_303)),
        vram_free_mib: None,
        driver_version: Some("580.65.06".to_owned()),
    };
    onboarding.detect_machine(&FakeGpu(card), &NoCpu).await;
    let place = ModelsFolderPlace {
        folder: "/data/Jarvis/models".to_owned(),
        disk: "/".to_owned(),
        free_bytes: Some(50_000_000_000),
    };
    let chosen = ModelsFolderPlace {
        folder: "/mnt/data/Jarvis/models".to_owned(),
        disk: "/".to_owned(),
        free_bytes: Some(90_000_000_000),
    };
    onboarding.set_models_location(Arc::new(FakeLocation {
        status: place.clone(),
        choice: chosen.clone(),
    }));
    onboarding.refresh_models_folder().await;

    let state = onboarding.state();
    let report = state.models_folder.expect("the folder was read");
    assert_eq!(report.folder, place.folder);
    assert_eq!(
        report.free_bytes,
        Some(jarvis_protocol::Bytes::new(50_000_000_000))
    );
    // The machine's proposed profile (16gb) is the catalogue's only model.
    assert_eq!(
        report.needed_bytes,
        Some(jarvis_protocol::Bytes::new(4_000))
    );

    let outcome = onboarding
        .try_handle(Command::OnboardingModelsFolder {
            folder: "/mnt/data".to_owned(),
        })
        .await
        .unwrap();
    assert!(
        matches!(&outcome, CommandOutcome::Onboarding { onboarding }
            if onboarding.models_folder.as_ref().is_some_and(|report| report.folder == chosen.folder)),
        "{outcome:?}"
    );
}
