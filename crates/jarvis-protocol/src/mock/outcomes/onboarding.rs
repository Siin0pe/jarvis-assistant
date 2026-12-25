//! The journey's demo state: the model step on a 16 GB RTX 5080, with
//! the catalogue the model step lists.

use crate::command::CommandOutcome;
use crate::gpu::{GpuBackend, GraphicsCard};
use crate::ids::ModelProfileId;
use crate::model::{CatalogueModel, ModelStrength};
use crate::onboarding::{
    MINIMUM_DRIVER_MAJOR, MachineState, OnboardingState, OnboardingStep, Processor,
};

/// `onboarding.restart`: the journey opened again at its first step, held in
/// memory and not written (ADR-0072 point 6), the machine and the catalogue
/// as the first launch reads them.
#[must_use]
pub fn onboarding_restarted() -> CommandOutcome {
    match onboarding() {
        CommandOutcome::Onboarding { mut onboarding } => {
            onboarding.step = OnboardingStep::Folder;
            onboarding.relaunched = true;
            CommandOutcome::Onboarding { onboarding }
        }
        other => other,
    }
}

/// `onboarding.get`, `.go`, and `.finish`: the journey open on
/// the model step, as the first launch shows it, the machine read on a
/// 16 GB RTX 5080.
#[must_use]
pub fn onboarding() -> CommandOutcome {
    CommandOutcome::Onboarding {
        onboarding: OnboardingState {
            steps: OnboardingStep::ALL.to_vec(),
            step: OnboardingStep::Model,
            open: true,
            relaunched: false,
            machine: Some(MachineState {
                card: Some(GraphicsCard {
                    name: Some("NVIDIA GeForce RTX 5080".to_owned()),
                    backend: GpuBackend::Cuda,
                    vram_total_mib: Some(crate::Mib::new(16_303)),
                    vram_free_mib: Some(crate::Mib::new(14_100)),
                    driver_version: Some("580.65.06".to_owned()),
                }),
                processor: Some(Processor {
                    name: Some("AMD Ryzen 9 9950X 16-Core Processor".to_owned()),
                    cores: Some(16),
                    threads: Some(32),
                    avx2: Some(true),
                }),
                memory_total_mib: Some(crate::Mib::new(65_536)),
                driver_minimum: MINIMUM_DRIVER_MAJOR,
                driver_too_old: false,
                proposed_profile: Some(ModelProfileId::new("16gb")),
                below_smallest_tier: false,
                brought_model_max_mib: Some(crate::Mib::new(15_279)),
                recommended_recognition: crate::RecognitionModel::Medium,
            }),
            models: vec![
                demo_model(
                    "4gb",
                    "Qwen3.5-4B",
                    3_413_361_504,
                    4_301,
                    4,
                    ModelStrength::ToolUse,
                    true,
                ),
                demo_model(
                    "8gb",
                    "Qwen3.5-9B",
                    6_598_688_544,
                    6_861,
                    8,
                    ModelStrength::Balanced,
                    true,
                ),
                demo_model(
                    "12gb",
                    "Qwen3.5-9B",
                    10_445_668_128,
                    10_035,
                    12,
                    ModelStrength::Precision,
                    true,
                ),
                demo_model(
                    "16gb",
                    "Qwen3.8-27B",
                    14_074_000_992,
                    14_848,
                    16,
                    ModelStrength::LargeDense,
                    true,
                ),
                demo_model(
                    "32gb",
                    "Qwen4-35B-A3B",
                    33_512_032_704,
                    21_709,
                    32,
                    ModelStrength::MostCapable,
                    false,
                ),
            ],
            profile_chosen: false,
            models_folder: None,
        },
    }
}

/// One model of the demo's catalogue.
fn demo_model(
    profile: &str,
    name: &str,
    download_bytes: u64,
    vram_mib: u32,
    card_gib: u32,
    strength: ModelStrength,
    fits: bool,
) -> CatalogueModel {
    CatalogueModel {
        profile: ModelProfileId::new(profile),
        name: name.to_owned(),
        download_bytes: crate::Bytes::new(download_bytes),
        vram_mib: crate::Mib::new(vram_mib),
        context_bytes_per_token: crate::Bytes::new(match profile {
            "16gb" => 34_816,
            "32gb" => 10_880,
            _ => 17_408,
        }),
        card_gib: crate::Gib::new(card_gib),
        strength,
        fits,
        fits_disk: true,
    }
}
