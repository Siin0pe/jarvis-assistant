//! The profiles of the language catalogue, one per model (ADR-0243,
//! ADR-0243): each names the `models.lock` entries of its model and of its
//! vision projector, and the application installs those of the selected
//! profile only.
//!
//! The picks come from the research of 2026-12-09; the S1 spike
//! checks them.

use std::path::Path;

use jarvis_protocol::{
    CatalogueModel, CatalogueTier, MissingModels, ModelPart, ModelProfile, ModelProfileId,
    ModelStrength, ProfileOrigin, RecognitionModel, SamplingValues, SavedProfiles, Thinking,
};

/// The name of the profile a GGUF file the user brought is recorded as
/// (`profile.add`). One such file at a time: bringing another
/// replaces it.
pub use jarvis_protocol::CUSTOM_PROFILE;

use crate::installed::bytes_to_download;
use crate::manifest::{Manifest, Model};

/// The address llama-server listens on for a local profile.
const BASE_URL: &str = jarvis_protocol::LOCAL_MODEL_SERVER;

/// The context every profile of the catalogue is sized for.
const CTX_SIZE: u32 = jarvis_protocol::CATALOGUE_CONTEXT;

/// The profile the first start selects until the onboarding lets
/// the user choose: the middle of the catalogue.
pub const DEFAULT_PROFILE: &str = "8gb";

/// How a model's author advises to draw its words.
struct Advice {
    answering: SamplingValues,
    thinking: SamplingValues,
}

/// Every Qwen of the catalogue when it does not think, from their model cards
/// (`https://huggingface.co/Qwen/Qwen3.5-9B`, "Best Practices").
const QWEN_ANSWERING: SamplingValues = SamplingValues {
    temperature: 0.7,
    top_p: 0.8,
    top_k: 20,
    min_p: 0.0,
    presence_penalty: 1.5,
};

const QWEN_3_5: Advice = Advice {
    answering: QWEN_ANSWERING,
    thinking: SamplingValues {
        temperature: 1.0,
        top_p: 0.95,
        ..QWEN_ANSWERING
    },
};

/// Qwen3.8 and Qwen4: no penalty when they think.
const QWEN_3_8: Advice = Advice {
    answering: QWEN_ANSWERING,
    thinking: SamplingValues {
        presence_penalty: 0.0,
        ..QWEN_3_5.thinking
    },
};

/// The same whether it thinks or not
/// (`https://recipes.vllm.ai/meta-models/Muse-Glimmer-1.5-30B`).
const GLIMMER_VALUES: SamplingValues = SamplingValues {
    temperature: 1.0,
    top_p: 0.95,
    top_k: 64,
    min_p: 0.0,
    presence_penalty: 0.0,
};

const GLIMMER: Advice = Advice {
    answering: GLIMMER_VALUES,
    thinking: GLIMMER_VALUES,
};

/// A rung of the catalogue: its profile's name, the `models.lock`
/// ids of its language model and its vision projector, and the size of the
/// card it is for. The research measured each model's use at a 32k context
/// with vision (ADR-0243, "Est. VRAM at 32k (text / + vision)"); the card's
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
    /// The bytes of KV cache in `q8_0` each token of context takes: 2 × KV
    /// heads × key length × full-attention layers × 1.0625, from the header
    /// of the file `models.lock` pins (computed, not measured).
    context_bytes_per_token: u32,
    /// What it does best, in the research note's words.
    strength: ModelStrength,
    sampling: Advice,
    /// Left out of what the catalogue offers (ADR-0243): the profile stays
    /// for the user who recorded it as their choice, so that choice keeps
    /// its model and downloads nothing new.
    retired: bool,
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
        context_bytes_per_token: 17_408,
        strength: ModelStrength::ToolUse,
        sampling: QWEN_3_5,
        retired: false,
    },
    Tier {
        name: "8gb",
        model_id: "qwen3.5-9b-q4-k-m",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 6.7 GiB with vision at 32k.
        size_gib: 8,
        model_name: "Qwen3.5-9B",
        vram_mib: 6_861,
        context_bytes_per_token: 17_408,
        strength: ModelStrength::Balanced,
        sampling: QWEN_3_5,
        retired: false,
    },
    // Retired (ADR-0243): the same model as `8gb` in `Q8_0`.
    Tier {
        name: "12gb",
        model_id: "qwen3.5-9b-q8-0",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 9.8 GiB with vision at 32k.
        size_gib: 12,
        model_name: "Qwen3.5-9B",
        vram_mib: 10_035,
        context_bytes_per_token: 17_408,
        strength: ModelStrength::Precision,
        sampling: QWEN_3_5,
        retired: true,
    },
    // Retired (ADR-0243): Qwen4-35B-A3B in ISTA-DASLab's GSQ-RCO IQ3_XXS,
    // the same model as `32gb` in a smaller build. The 27B dense
    // model under `16gb` is the 16 GB card's model.
    Tier {
        name: "16gb-qwen4",
        model_id: "qwen4-35b-a3b-gsq-iq3-xxs",
        mmproj_id: "qwen4-35b-a3b-mmproj",
        // An estimate, not measured, rounded up for margin: the
        // 14.03 GB its model card puts on the GPU (13,380 MiB), the projector
        // (586 MiB) and the 1,422 MiB the 27B row leaves for its KV cache and
        // compute make 14,966 MiB, an upper bound as only Qwen4's 10
        // sparse-attention layers hold a KV cache; 15 GiB kept. The proposal
        // reads the card size, never this figure.
        size_gib: 16,
        model_name: "Qwen4-35B-A3B",
        vram_mib: 15_360,
        context_bytes_per_token: 10_880,
        strength: ModelStrength::FastLarge,
        sampling: QWEN_3_8,
        retired: true,
    },
    Tier {
        name: "16gb",
        model_id: "qwen3.8-27b-ud-q3-k-xl",
        mmproj_id: "qwen3.8-27b-mmproj",
        // The model uses 14.5 GiB with vision at 32k.
        size_gib: 16,
        model_name: "Qwen3.8-27B",
        vram_mib: 14_848,
        context_bytes_per_token: 34_816,
        strength: ModelStrength::LargeDense,
        sampling: QWEN_3_8,
        retired: false,
    },
    // A 24 GB card, though the profile keeps the name `32gb` its recorded
    // choices carry (ADR-0243): the model uses 21.2 GiB with vision at 32k.
    Tier {
        name: "32gb",
        model_id: "qwen4-35b-a3b-q4-k-m",
        mmproj_id: "qwen4-35b-a3b-mmproj",
        size_gib: 24,
        model_name: "Qwen4-35B-A3B",
        vram_mib: 21_709,
        context_bytes_per_token: 10_880,
        strength: ModelStrength::MostCapable,
        sampling: QWEN_3_8,
        retired: false,
    },
    // Second model at 24 GB (ADR-0242, ADR-0243): Muse-Glimmer-1.5-30B Q4_K_M
    // beside Qwen4-35B-A3B, which stays first and so the one proposed; both
    // also selectable on smaller GPUs with enough RAM through automatic
    // weight offloading.
    Tier {
        name: "32gb-glimmer",
        model_id: "muse-glimmer-1.5-30b-q4-k-m",
        mmproj_id: "muse-glimmer-1.5-30b-mmproj",
        // Estimate (not measured on a 32 GB card, ADR-0242): 17.92 GiB weights
        // (18,355 MiB) + 1.91 GiB Q8_0 vision projector on GPU (1,960 MiB) +
        // ~1.66 GiB KV cache and compute buffers = 22,016 MiB (21.5 GiB).
        size_gib: 24,
        model_name: "Muse-Glimmer-1.5-30B",
        vram_mib: 22_016,
        context_bytes_per_token: 7_072,
        strength: ModelStrength::DenseCapable,
        sampling: GLIMMER,
        retired: false,
    },
];

/// Whether the catalogue offers `tier`: every tier not retired, and a retired
/// one to the user whose recorded choice it is (`chosen`), so it stays listed
/// and named for them and for no one else.
fn offered(tier: &Tier, chosen: Option<&ModelProfileId>) -> bool {
    !tier.retired || chosen.is_some_and(|name| name.as_str() == tier.name)
}

/// How the author of the model of `profile` advises to draw its words, when it
/// is one of the catalogue: the server's own values fit no model in particular.
#[must_use]
pub fn advised_sampling(profile: &str, thinking: Thinking) -> Option<SamplingValues> {
    let advice = &TIERS.iter().find(|tier| tier.name == profile)?.sampling;
    Some(match thinking {
        Thinking::Off => advice.answering,
        Thinking::Unlimited => advice.thinking,
    })
}

/// The model that finds the tools close to a request, and its file; `None`
/// when `manifest` holds none.
#[must_use]
pub fn tool_search_model(manifest: &Manifest) -> Option<(&str, &str)> {
    let (model, _) = manifest
        .needed()
        .find(|(_, part)| *part == ModelPart::Tools)?;
    Some((&model.id, &model.files.first()?.name))
}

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
/// A tier whose entries are not in `manifest` is left out, and so is a
/// retired one unless it is `chosen`, the choice recorded in `config.toml`.
#[must_use]
pub fn size_profiles(manifest: &Manifest, chosen: Option<&ModelProfileId>) -> Vec<ModelProfile> {
    TIERS
        .iter()
        .filter(|tier| offered(tier, chosen))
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
/// tier whose entries are not in `manifest` is left out, and a retired tier
/// always is: a recorded choice never makes it a recommendation.
#[must_use]
pub fn tiers(manifest: &Manifest) -> Vec<CatalogueTier> {
    TIERS
        .iter()
        .filter(|tier| {
            !tier.retired
                && first_file(manifest, tier.model_id).is_some()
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

/// The models every first launch downloads: those of `manifest` for listening,
/// the voices and the tools' search, but the recognition models other than the
/// light one, which the user chooses later.
fn common_models(manifest: &Manifest) -> impl Iterator<Item = &Model> {
    let chosen_later = |id: &str| {
        RecognitionModel::ALL
            .iter()
            .any(|model| *model != RecognitionModel::Light && model.model_id() == id)
    };
    manifest
        .needed()
        .filter(|(_, part)| {
            matches!(
                part,
                ModelPart::Listening | ModelPart::Voice | ModelPart::Tools
            )
        })
        .map(|(model, _)| model)
        .filter(move |model| !chosen_later(&model.id))
}

/// What the models folder `dest` does not hold yet, for every first launch
/// and each profile of the catalogue, a retired one included: a recorded
/// choice may name it. Blocking.
#[must_use]
pub fn missing(manifest: &Manifest, dest: &Path) -> MissingModels {
    let entry = |id: &str| Some(bytes_to_download(dest, manifest.model(id).ok()?));
    MissingModels {
        common: common_models(manifest)
            .map(|model| bytes_to_download(dest, model))
            .sum(),
        recognition: RecognitionModel::ALL
            .into_iter()
            .filter(|model| *model != RecognitionModel::Light)
            .filter_map(|model| Some((model, entry(model.model_id())?)))
            .collect(),
        profiles: TIERS
            .iter()
            .filter_map(|tier| {
                let needed = entry(tier.model_id)? + entry(tier.mmproj_id)?;
                Some((ModelProfileId::new(tier.name), needed))
            })
            .collect(),
    }
}

/// The language models the journey's « Le modèle » step offers,
/// from `models.lock`: each tier's name, the bytes it downloads (its model
/// and its vision projector), the video memory the research note estimates
/// and what it does best. `fits` and `fits_disk` start `true`; the core
/// judges the card and the disk it found. A tier whose entries are not in `manifest` is left out, and so is a
/// retired one unless it is `chosen`.
#[must_use]
pub fn models(manifest: &Manifest, chosen: Option<&ModelProfileId>) -> Vec<CatalogueModel> {
    TIERS
        .iter()
        .filter(|tier| offered(tier, chosen))
        .filter_map(|tier| {
            let model = download_bytes(manifest, tier.model_id)?;
            let vision = download_bytes(manifest, tier.mmproj_id)?;
            Some(CatalogueModel {
                profile: ModelProfileId::new(tier.name),
                name: tier.model_name.to_owned(),
                download_bytes: jarvis_protocol::Bytes::new(model + vision),
                vram_mib: jarvis_protocol::Mib::new(tier.vram_mib),
                context_bytes_per_token: jarvis_protocol::Bytes::new(u64::from(
                    tier.context_bytes_per_token,
                )),
                card_gib: jarvis_protocol::Gib::new(tier.size_gib),
                strength: tier.strength,
                fits: true,
                fits_disk: true,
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
/// first start), the catalogue with [`DEFAULT_PROFILE`] active, and the
/// retired profile the saved choice names, if any. The user's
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
        size_profiles(manifest, saved.active.as_ref())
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
