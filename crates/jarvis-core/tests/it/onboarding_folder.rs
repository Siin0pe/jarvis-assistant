//! Choosing the models folder on the first launch (ADR-0129): the state
//! carries the folder, its disk's free space and the space needed, and
//! `onboarding.models_folder` records a checked choice before any download.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_core::{EventBus, Onboarding, OnboardingHost};
use jarvis_protocol::mock::MockSettingsStore;
use jarvis_protocol::{
    CatalogueModel, CatalogueTier, Command, CommandError, CommandOutcome, CpuProbe, GpuBackend,
    GpuProbe, GpuSample, GraphicsCard, Hardware, MissingModels, ModelProfileId, ModelStrength,
    ModelsFolderPlace, ModelsFolderProblem, ModelsLocation, OnboardingProgress, OnboardingStep,
    WantedModels,
};

struct FakeGpu(GraphicsCard);

#[async_trait]
impl GpuProbe for FakeGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }

    async fn card(&self) -> Option<GraphicsCard> {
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
        _acceptable: &[WantedModels],
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem> {
        Ok(self.choice.clone())
    }
}

/// The 16gb profile's `bytes`, listening and the voices still to download.
fn missing(bytes: u64) -> MissingModels {
    MissingModels {
        speech: 500,
        recognition: Vec::new(),
        profiles: vec![(ModelProfileId::new("16gb"), bytes)],
    }
}

fn card() -> GraphicsCard {
    GraphicsCard {
        name: Some("NVIDIA GeForce RTX 5080".to_owned()),
        backend: GpuBackend::Cuda,
        vram_total_mib: Some(jarvis_protocol::Mib::new(16_303)),
        vram_free_mib: None,
        driver_version: Some("580.65.06".to_owned()),
    }
}

fn catalogue_model(profile: &str, card_gib: u32) -> CatalogueModel {
    CatalogueModel {
        profile: ModelProfileId::new(profile),
        name: profile.to_owned(),
        download_bytes: jarvis_protocol::Bytes::new(4_000),
        vram_mib: jarvis_protocol::Mib::new(1_000),
        context_bytes_per_token: jarvis_protocol::Bytes::new(17_408),
        card_gib: jarvis_protocol::Gib::new(card_gib),
        strength: ModelStrength::LargeDense,
        fits: true,
        fits_disk: true,
    }
}

/// The journey as `config.toml` left it, `stored`.
fn journey_from(stored: Option<OnboardingProgress>) -> Onboarding {
    let tiers = vec![CatalogueTier {
        profile: ModelProfileId::new("16gb"),
        size_gib: jarvis_protocol::Gib::new(16),
    }];
    let model = catalogue_model("16gb", 16);
    let onboarding = Onboarding::new(
        EventBus::new(),
        Arc::new(MockSettingsStore::new(true)),
        stored,
        tiers,
        vec![model],
    );
    onboarding.set_host(Arc::new(Host));
    onboarding
}

#[tokio::test]
async fn the_folder_step_shows_the_folder_and_records_a_new_one() {
    let onboarding = journey_from(None);
    onboarding.detect_machine(&FakeGpu(card()), &NoCpu).await;
    let place = ModelsFolderPlace {
        folder: "/data/Jarvis/models".to_owned(),
        disk: "/".to_owned(),
        free_bytes: Some(50_000_000_000),
        reserve_bytes: 0,
        missing: missing(4_000),
    };
    let chosen = ModelsFolderPlace {
        folder: "/mnt/data/Jarvis/models".to_owned(),
        disk: "/".to_owned(),
        free_bytes: Some(90_000_000_000),
        reserve_bytes: 0,
        missing: missing(0),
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
    assert!(report.changeable);
    // The machine's proposed profile (16gb) is the catalogue's only model,
    // and listening and the voices take 500.
    assert_eq!(
        report.needed_bytes,
        Some(jarvis_protocol::Bytes::new(4_500))
    );

    let outcome = onboarding
        .try_handle(Command::OnboardingModelsFolder {
            folder: "/mnt/data".to_owned(),
        })
        .await
        .unwrap();
    assert!(
        matches!(&outcome, CommandOutcome::Onboarding { onboarding }
        if onboarding.models_folder.as_ref().is_some_and(|report| {
            // The chosen folder holds the profile's model already.
            report.folder == chosen.folder
                && report.needed_bytes == Some(jarvis_protocol::Bytes::new(500))
        })),
        "{outcome:?}"
    );
}

/// A folder whose missing models change between two readings.
struct Downloading(parking_lot::Mutex<u64>);

impl ModelsLocation for Downloading {
    fn status(&self) -> ModelsFolderPlace {
        ModelsFolderPlace {
            folder: "/data/Jarvis/models".to_owned(),
            disk: "/".to_owned(),
            free_bytes: Some(5_000),
            reserve_bytes: 1_000,
            missing: missing(*self.0.lock()),
        }
    }

    fn choose(
        &self,
        _choice: &str,
        _acceptable: &[WantedModels],
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem> {
        Err(ModelsFolderProblem::Unavailable)
    }
}

#[tokio::test]
async fn reopening_the_journey_counts_what_is_still_missing_now() {
    let onboarding = journey_from(Some(OnboardingProgress::Done));
    onboarding.detect_machine(&FakeGpu(card()), &NoCpu).await;
    let location = Arc::new(Downloading(parking_lot::Mutex::new(4_000)));
    onboarding.set_models_location(Arc::clone(&location) as Arc<dyn ModelsLocation>);
    onboarding.refresh_models_folder().await;
    *location.0.lock() = 0;

    let outcome = onboarding
        .try_handle(Command::OnboardingRestart)
        .await
        .unwrap();

    assert!(
        matches!(&outcome, CommandOutcome::Onboarding { onboarding }
            if onboarding.models_folder.as_ref().and_then(|report| report.needed_bytes)
                == Some(jarvis_protocol::Bytes::new(500))),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn the_folder_step_is_not_left_until_the_disk_has_room() {
    let onboarding = journey_from(None);
    onboarding.detect_machine(&FakeGpu(card()), &NoCpu).await;
    // 4 001 for the profile, 500 for the speech, 1 000 kept free: 5 501.
    let location = Arc::new(Downloading(parking_lot::Mutex::new(4_001)));
    onboarding.set_models_location(Arc::clone(&location) as Arc<dyn ModelsLocation>);
    let next = || {
        onboarding.try_handle(Command::OnboardingGo {
            step: OnboardingStep::Welcome,
        })
    };

    assert_eq!(
        next().await.unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::ModelsFolderRefused {
                reason: ModelsFolderProblem::DiskFull
            }
        }
    );
    assert_eq!(onboarding.state().step, OnboardingStep::Folder);
    assert!(!onboarding.downloads_allowed());

    // The user made room and tries again.
    *location.0.lock() = 3_500;
    next().await.unwrap();
    assert_eq!(onboarding.state().step, OnboardingStep::Welcome);
    assert!(onboarding.downloads_allowed());
}

/// 5 000 bytes free, 1 000 of them kept: 3 500 for the language model beside
/// the 500 of the speech. The 16gb profile asks 9 000, the 8gb one 3 500
/// until `eight_bytes` changes it, the 4gb one 2 000.
struct SmallDisk {
    eight_bytes: parking_lot::Mutex<u64>,
}

impl ModelsLocation for SmallDisk {
    fn status(&self) -> ModelsFolderPlace {
        ModelsFolderPlace {
            folder: "/data/Jarvis/models".to_owned(),
            disk: "/".to_owned(),
            free_bytes: Some(5_000),
            reserve_bytes: 1_000,
            missing: MissingModels {
                profiles: vec![
                    (ModelProfileId::new("4gb"), 2_000),
                    (ModelProfileId::new("8gb"), *self.eight_bytes.lock()),
                    (ModelProfileId::new("16gb"), 9_000),
                ],
                ..missing(0)
            },
        }
    }

    fn choose(
        &self,
        _choice: &str,
        _acceptable: &[WantedModels],
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem> {
        Err(ModelsFolderProblem::Unavailable)
    }
}

/// A host whose user chose `profile`, `None` before the choice.
struct Choosing(parking_lot::Mutex<Option<ModelProfileId>>);

impl OnboardingHost for Choosing {
    fn profile_chosen(&self) -> bool {
        self.0.lock().is_some()
    }

    fn active_profile(&self) -> Option<ModelProfileId> {
        self.0.lock().clone()
    }

    fn models_ready(&self) -> bool {
        false
    }

    fn models_wanted(&self) {}
}

#[tokio::test]
async fn a_small_disk_is_proposed_the_best_model_it_holds_and_keeps_its_room() {
    let sizes = [("4gb", 4), ("8gb", 8), ("16gb", 16)];
    let tiers = sizes.map(|(name, gib)| CatalogueTier {
        profile: ModelProfileId::new(name),
        size_gib: jarvis_protocol::Gib::new(gib),
    });
    let models = sizes.map(|(name, gib)| catalogue_model(name, gib));
    let onboarding = Onboarding::new(
        EventBus::new(),
        Arc::new(MockSettingsStore::new(true)),
        None,
        tiers.to_vec(),
        models.to_vec(),
    );
    let host = Arc::new(Choosing(parking_lot::Mutex::new(None)));
    onboarding.set_host(Arc::clone(&host) as Arc<dyn OnboardingHost>);
    onboarding.detect_machine(&FakeGpu(card()), &NoCpu).await;
    let disk = Arc::new(SmallDisk {
        eight_bytes: parking_lot::Mutex::new(3_500),
    });
    onboarding.set_models_location(Arc::clone(&disk) as Arc<dyn ModelsLocation>);
    onboarding.refresh_models_folder().await;

    let state = onboarding.state();
    let report = state.models_folder.unwrap();
    assert!(report.lighter_model);
    assert_eq!(
        report.needed_bytes,
        Some(jarvis_protocol::Bytes::new(4_000))
    );
    assert_eq!(
        state.machine.unwrap().proposed_profile,
        Some(ModelProfileId::new("8gb"))
    );
    let on_disk: Vec<_> = state.models.iter().map(|model| model.fits_disk).collect();
    assert_eq!(on_disk, [true, true, false]);

    let go = |step| onboarding.try_handle(Command::OnboardingGo { step });
    for step in [
        OnboardingStep::Welcome,
        OnboardingStep::Machine,
        OnboardingStep::Model,
    ] {
        go(step).await.unwrap();
        assert_eq!(onboarding.state().step, step);
    }
    // The disk filled up meanwhile: the chosen model no longer fits.
    *host.0.lock() = Some(ModelProfileId::new("8gb"));
    *disk.eight_bytes.lock() = 3_501;
    let refused = go(OnboardingStep::Voice).await.unwrap();
    assert!(
        matches!(
            refused,
            CommandOutcome::Rejected {
                error: CommandError::ModelsFolderRefused {
                    reason: ModelsFolderProblem::DiskFull
                }
            }
        ),
        "{refused:?}"
    );
    *host.0.lock() = Some(ModelProfileId::new("4gb"));
    go(OnboardingStep::Voice).await.unwrap();
    assert_eq!(onboarding.state().step, OnboardingStep::Voice);
}
