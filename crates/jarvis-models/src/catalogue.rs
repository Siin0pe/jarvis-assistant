//! The profiles of the language catalogue, one per GPU memory size
//! (ADR-0071): each names the `models.lock` entries of its model
//! and of its vision projector, and the application installs those of the
//! selected profile only.
//!
//! The picks come from the research of 2026-12-09; the S1 spike
//! checks them.

use jarvis_protocol::{
    CatalogueModel, CatalogueTier, ModelProfile, ModelProfileId, ModelStrength, ProfileOrigin,
    SavedProfiles,
};

/// The name of the profile a GGUF file the user brought is recorded as
/// (`profile.add`). One such file at a time: bringing another
/// replaces it.
pub use jarvis_protocol::CUSTOM_PROFILE;

use crate::manifest::Manifest;

/// The address llama-server listens on for a local profile.
const BASE_URL: &str = jarvis_protocol::LOCAL_MODEL_SERVER;

/// The context every profile of the catalogue is sized for.
const CTX_SIZE: u32 = jarvis_protocol::CATALOGUE_CONTEXT;

/// The profile the first start selects until the onboarding lets
/// the user choose: the middle of the catalogue.
pub const DEFAULT_PROFILE: &str = "8gb";

/// A rung of the catalogue: its profile's name, the `models.lock`
/// ids of its language model and its vision projector, and the size of the
/// card it is for. The research measured each model's use at a 32k context
/// with vision (ADR-0071, « Est. VRAM at 32k (text / + vision) »); the card's
/// size less that estimate is the margin the catalogue leaves for the
/// desktop.
struct Tier {
    name: &'static str,
    model_id: &'static str,
    mmproj_id: &'static str,
    size_gib: u32,
    /// The model's name, as the research note gives it.
    model_name: &'static str,
    /// The video memory the model uses at a 32k context with vision, in
    /// MiB: the research note's estimate, 4.2 GiB for the 4 GB
    /// tier, rounded to the MiB.
    vram_mib: u32,
    /// What it does best, in the research note's words.
    strength: ModelStrength,
}

const TIERS: [Tier; 7] = [
    Tier {
        name: "4gb",
        model_id: "qwen3.5-4b-q4-k-m",
        mmproj_id: "qwen3.5-4b-mmproj",
        // The model uses 4.2 GiB with vision at 32k.
        size_gib: 4,
        model_name: "Qwen3.5-4B",
        vram_mib: 4_301,
        strength: ModelStrength::ToolUse,
    },
    Tier {
        name: "8gb",
        model_id: "qwen3.5-9b-q4-k-m",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 6.7 GiB with vision at 32k.
        size_gib: 8,
        model_name: "Qwen3.5-9B",
        vram_mib: 6_861,
        strength: ModelStrength::Balanced,
    },
    Tier {
        name: "12gb",
        model_id: "qwen3.5-9b-q8-0",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 9.8 GiB with vision at 32k.
        size_gib: 12,
        model_name: "Qwen3.5-9B",
        vram_mib: 10_035,
        strength: ModelStrength::Precision,
    },
    // Two models for a 16 GB card (ADR-0087): Qwen4-35B-A3B in ISTA-DASLab's
    // GSQ-RCO IQ3_XXS first, the one proposed (the first of a card size
    // wins), and the 27B dense model under the profile `16gb`, so a `16gb`
    // recorded in `config.toml` keeps its model.
    Tier {
        name: "16gb-qwen4",
        model_id: "qwen4-35b-a3b-gsq-iq3-xxs",
        mmproj_id: "qwen4-35b-a3b-mmproj",
        // An estimate, not measured, rounded up for margin (ADR-0087): the
        // 14.03 GB its model card puts on the GPU (13,380 MiB), the projector
        // (586 MiB) and the 1,422 MiB the 27B row leaves for its KV cache and
        // compute make 14,966 MiB, an upper bound as only Qwen4's 10
        // sparse-attention layers hold a KV cache; 15 GiB kept. The proposal
        // reads the card size, never this figure.
        size_gib: 16,
        model_name: "Qwen4-35B-A3B",
        vram_mib: 15_360,
        strength: ModelStrength::FastLarge,
    },
    Tier {
        name: "16gb",
        model_id: "qwen3.8-27b-ud-q3-k-xl",
        mmproj_id: "qwen3.8-27b-mmproj",
        // The model uses 14.5 GiB with vision at 32k.
        size_gib: 16,
        model_name: "Qwen3.8-27B",
        vram_mib: 14_848,
        strength: ModelStrength::LargeDense,
    },
    Tier {
        name: "32gb",
        model_id: "qwen4-35b-a3b-q4-k-m",
        mmproj_id: "qwen4-35b-a3b-mmproj",
        // The model uses 21.2 GiB with vision at 32k.
        size_gib: 32,
        model_name: "Qwen4-35B-A3B",
        vram_mib: 21_709,
        strength: ModelStrength::MostCapable,
    },
    // Second model at 32 GB (ADR-0117): Muse-Glimmer-1.5-30B Q4_K_M beside
    // Qwen4-35B-A3B, both also selectable on smaller GPUs with enough RAM
    // through automatic weight offloading.
    Tier {
        name: "32gb-glimmer",
        model_id: "muse-glimmer-1.5-30b-q4-k-m",
        mmproj_id: "muse-glimmer-1.5-30b-mmproj",
        // Estimate (not measured on a 32 GB card, ADR-0117): 17.92 GiB weights
        // (18,355 MiB) + 1.91 GiB Q8_0 vision projector on GPU (1,960 MiB) +
        // ~1.66 GiB KV cache and compute buffers = 22,016 MiB (21.5 GiB).
        size_gib: 32,
        model_name: "Muse-Glimmer-1.5-30B",
        vram_mib: 22_016,
        strength: ModelStrength::DenseCapable,
    },
];

/// The first file of `id`'s entry, when `manifest` holds it.
fn first_file(manifest: &Manifest, id: &str) -> Option<String> {
    manifest
        .model(id)
        .ok()
        .and_then(|model| model.files.first())
        .map(|file| file.name.clone())
}

/// The profiles of the catalogue that `manifest` holds, each linked to its
/// entries: `model` is the first file of the model's entry (the first part
/// of a split model, which llama-server loads the others from).
/// A tier whose entries are not in `manifest` is left out.
#[must_use]
pub fn size_profiles(manifest: &Manifest) -> Vec<ModelProfile> {
    TIERS
        .iter()
        .filter_map(|tier| {
            Some(ModelProfile {
                name: ModelProfileId::new(tier.name),
                origin: ProfileOrigin::Catalogue {
                    model_id: tier.model_id.to_owned(),
                    mmproj_id: Some(tier.mmproj_id.to_owned()),
                },
                base_url: BASE_URL.to_owned(),
                model: first_file(manifest, tier.model_id)?,
                mmproj: Some(first_file(manifest, tier.mmproj_id)?),
                ctx_size: CTX_SIZE,
                local: true,
            })
        })
        .collect()
}

/// The catalogue's tiers that `manifest` holds, for the onboarding's
/// proposal: the profiles and the size of the card each is for. A
/// tier whose entries are not in `manifest` is left out.
#[must_use]
pub fn tiers(manifest: &Manifest) -> Vec<CatalogueTier> {
    TIERS
        .iter()
        .filter(|tier| {
            first_file(manifest, tier.model_id).is_some()
                && first_file(manifest, tier.mmproj_id).is_some()
        })
        .map(|tier| CatalogueTier {
            profile: ModelProfileId::new(tier.name),
            size_gib: jarvis_protocol::Gib::new(tier.size_gib),
        })
        .collect()
}

/// The bytes of `id`'s entry in `manifest`, all files together.
fn download_bytes(manifest: &Manifest, id: &str) -> Option<u64> {
    let model = manifest.model(id).ok()?;
    Some(model.files.iter().map(|file| file.size).sum())
}

/// The language models the journey's « Le modèle » step offers,
/// from `models.lock`: each tier's name, the bytes it downloads (its model
/// and its vision projector), the video memory the research note estimates
/// and what it does best. `fits` starts `true`; the core judges the card it
/// found. A tier whose entries are not in `manifest` is left out.
#[must_use]
pub fn models(manifest: &Manifest) -> Vec<CatalogueModel> {
    TIERS
        .iter()
        .filter_map(|tier| {
            let model = download_bytes(manifest, tier.model_id)?;
            let vision = download_bytes(manifest, tier.mmproj_id)?;
            Some(CatalogueModel {
                profile: ModelProfileId::new(tier.name),
                name: tier.model_name.to_owned(),
                download_bytes: jarvis_protocol::Bytes::new(model + vision),
                vram_mib: jarvis_protocol::Mib::new(tier.vram_mib),
                card_gib: jarvis_protocol::Gib::new(tier.size_gib),
                strength: tier.strength,
                fits: true,
            })
        })
        .collect()
}

/// The profile of the GGUF file the user brought: read where it
/// is, never copied, at an absolute path on their disk.
#[must_use]
pub fn custom_profile(path: &str) -> ModelProfile {
    ModelProfile::custom(path)
}

/// `saved` as read from `config.toml`, or, when it holds no profile (a
/// first start), the catalogue with [`DEFAULT_PROFILE`] active. The user's
/// own GGUF file (`custom`) is added beside them, unless a profile
/// already has its name. The catalogue is not written to the file: the
/// user's own profiles replace it whole.
#[must_use]
pub fn or_catalogue(
    saved: SavedProfiles,
    manifest: &Manifest,
    custom: Option<&str>,
) -> SavedProfiles {
    let mut profiles = if saved.profiles.is_empty() {
        size_profiles(manifest)
    } else {
        saved.profiles
    };
    if let Some(path) = custom
        && !profiles
            .iter()
            .any(|profile| profile.name.as_str() == CUSTOM_PROFILE)
    {
        profiles.push(custom_profile(path));
    }
    let active = saved
        .active
        .or_else(|| Some(ModelProfileId::new(DEFAULT_PROFILE)))
        .filter(|name| profiles.iter().any(|profile| &profile.name == name));
    SavedProfiles { profiles, active }
}

#[cfg(test)]
mod tests;
