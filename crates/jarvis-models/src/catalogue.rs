//! The profiles of the language catalogue, one per GPU memory size
//! (JAR-253, ADR-0071): each names the `models.lock` entries of its model
//! and of its vision projector, and the application installs those of the
//! selected profile only.
//!
//! The picks come from the research of 2026-12-09 and are **to be confirmed
//! by the S1 spike (JAR-41)**.

use jarvis_protocol::{
    CatalogueModel, CatalogueTier, ModelProfile, ModelProfileId, ModelStrength, ProfileKind,
    SavedProfiles,
};

/// The name of the profile a GGUF file the user brought is recorded as
/// (`profile.add`, JAR-265). One such file at a time: bringing another
/// replaces it.
pub use jarvis_protocol::CUSTOM_PROFILE;

use crate::manifest::Manifest;

/// The address llama-server listens on for a local profile.
const BASE_URL: &str = "http://127.0.0.1:8080";

/// The context every profile of the catalogue is sized for.
const CTX_SIZE: u32 = 32_768;

/// The profile the first start selects until the onboarding (JAR-255) lets
/// the user choose: the middle of the catalogue.
pub const DEFAULT_PROFILE: &str = "8gb";

/// A rung of the catalogue: its profile's name and kind, the `models.lock`
/// ids of its language model and its vision projector, and the size of the
/// card it is for. The research measured each model's use at a 32k context
/// with vision (ADR-0071, « Est. VRAM at 32k (text / + vision) »); the card's
/// size less that estimate is the margin the catalogue leaves for the
/// desktop.
struct Tier {
    name: &'static str,
    kind: ProfileKind,
    model_id: &'static str,
    mmproj_id: &'static str,
    size_gib: u32,
    /// The model's name, as the research note gives it (JAR-265).
    model_name: &'static str,
    /// The video memory the model uses at a 32k context with vision, in
    /// MiB: the research note's estimate (JAR-253), 4.2 GiB for the 4 GB
    /// tier, rounded to the MiB.
    vram_mib: u32,
    /// What it does best, in the research note's words (JAR-265).
    strength: ModelStrength,
}

const TIERS: [Tier; 5] = [
    Tier {
        name: "4gb",
        kind: ProfileKind::Light,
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
        kind: ProfileKind::Light,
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
        kind: ProfileKind::Light,
        model_id: "qwen3.5-9b-q8-0",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 9.8 GiB with vision at 32k.
        size_gib: 12,
        model_name: "Qwen3.5-9B",
        vram_mib: 10_035,
        strength: ModelStrength::Precision,
    },
    Tier {
        name: "16gb",
        kind: ProfileKind::Standard,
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
        kind: ProfileKind::Standard,
        model_id: "qwen4-35b-a3b-q4-k-m",
        mmproj_id: "qwen4-35b-a3b-mmproj",
        // The model uses 21.2 GiB with vision at 32k.
        size_gib: 32,
        model_name: "Qwen4-35B-A3B",
        vram_mib: 21_709,
        strength: ModelStrength::MostCapable,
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
                kind: tier.kind,
                base_url: BASE_URL.to_owned(),
                model: first_file(manifest, tier.model_id)?,
                mmproj: Some(first_file(manifest, tier.mmproj_id)?),
                model_id: Some(tier.model_id.to_owned()),
                mmproj_id: Some(tier.mmproj_id.to_owned()),
                model_path: None,
                ctx_size: CTX_SIZE,
                local: true,
            })
        })
        .collect()
}

/// The catalogue's tiers that `manifest` holds, for the onboarding's
/// proposal (JAR-262): the profiles and the size of the card each is for. A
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
            size_gib: tier.size_gib,
        })
        .collect()
}

/// The bytes of `id`'s entry in `manifest`, all files together.
fn download_bytes(manifest: &Manifest, id: &str) -> Option<u64> {
    let model = manifest.model(id).ok()?;
    Some(model.files.iter().map(|file| file.size).sum())
}

/// The language models the journey's « Le modèle » step offers (JAR-265),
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
                download_bytes: model + vision,
                vram_mib: tier.vram_mib,
                card_gib: tier.size_gib,
                strength: tier.strength,
                fits: true,
            })
        })
        .collect()
}

/// The profile of the GGUF file the user brought (JAR-265): read where it
/// is, never copied, at an absolute path on their disk.
#[must_use]
pub fn custom_profile(path: &str) -> ModelProfile {
    ModelProfile::custom(path)
}

/// `saved` as read from `config.toml`, or, when it holds no profile (a
/// first start), the catalogue with [`DEFAULT_PROFILE`] active. The user's
/// own GGUF file (`custom`, JAR-265) is added beside them, unless a profile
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
mod tests {
    use jarvis_protocol::ModelPart;

    use super::*;

    #[test]
    fn every_size_links_to_a_language_entry_and_a_vision_entry_of_the_real_lock() {
        let manifest = Manifest::bundled().unwrap();

        let profiles = size_profiles(&manifest);

        assert_eq!(profiles.len(), TIERS.len(), "a tier has no entry");
        for profile in &profiles {
            let model = manifest
                .model(profile.model_id.as_deref().unwrap())
                .unwrap();
            let mmproj = manifest
                .model(profile.mmproj_id.as_deref().unwrap())
                .unwrap();
            assert_eq!(model.app, Some(ModelPart::Language), "{}", profile.name);
            assert_eq!(mmproj.app, Some(ModelPart::Vision), "{}", profile.name);
            assert_eq!(model.files[0].name, profile.model);
            assert_eq!(mmproj.files[0].name, profile.mmproj.clone().unwrap());
            assert_eq!(model.license, "Apache-2.0");
        }
        assert!(
            profiles
                .iter()
                .any(|profile| profile.name.as_str() == DEFAULT_PROFILE)
        );
    }

    #[test]
    fn a_first_start_with_no_profile_gets_the_catalogue_and_the_default_active() {
        let manifest = Manifest::bundled().unwrap();
        let saved = SavedProfiles {
            profiles: Vec::new(),
            active: None,
        };

        let seeded = or_catalogue(saved, &manifest, None);

        assert_eq!(seeded.profiles.len(), TIERS.len());
        assert_eq!(seeded.active, Some(ModelProfileId::new(DEFAULT_PROFILE)));
    }

    #[test]
    fn a_profile_of_the_user_keeps_the_catalogue_out() {
        let manifest = Manifest::bundled().unwrap();
        let mine = size_profiles(&manifest).remove(0);
        let saved = SavedProfiles {
            profiles: vec![mine],
            active: None,
        };

        assert_eq!(or_catalogue(saved.clone(), &manifest, None), saved);
        // A brought file sits beside the user's own profiles too, so a
        // recorded `activeProfile = "custom"` still resolves after the
        // user writes a profile by hand.
        let with_custom = or_catalogue(saved.clone(), &manifest, Some("/models/mine.gguf"));
        assert_eq!(with_custom.profiles.len(), 2);
        assert_eq!(
            with_custom.profiles.last().unwrap().name.as_str(),
            CUSTOM_PROFILE
        );
        assert_eq!(with_custom.active, saved.active);
    }

    #[test]
    fn an_active_size_of_the_catalogue_is_kept_and_an_unknown_one_is_not_invented() {
        let manifest = Manifest::bundled().unwrap();
        let chosen = Some(ModelProfileId::new("16gb"));
        let saved = |active| SavedProfiles {
            profiles: Vec::new(),
            active,
        };

        assert_eq!(
            or_catalogue(saved(chosen.clone()), &manifest, None).active,
            chosen
        );
        assert_eq!(
            or_catalogue(saved(Some(ModelProfileId::new("local"))), &manifest, None).active,
            None
        );
    }

    #[test]
    fn the_catalogue_has_one_profile_per_size_and_unique_names() {
        let names: Vec<_> = TIERS.iter().map(|tier| tier.name).collect();
        assert_eq!(names, ["4gb", "8gb", "12gb", "16gb", "32gb"]);
    }

    #[test]
    fn a_tier_missing_from_the_manifest_is_left_out() {
        let manifest = Manifest::from_toml("version = 1").unwrap();
        assert_eq!(size_profiles(&manifest), Vec::new());
        assert_eq!(tiers(&manifest), Vec::new());
    }

    #[test]
    fn the_journey_proposes_from_the_catalogues_own_card_sizes() {
        // One rung per card size of the research (ADR-0071), its profile's
        // name saying the size. The onboarding's rule reads these, never a
        // list of its own.
        let sizes: Vec<_> = tiers(&Manifest::bundled().unwrap())
            .into_iter()
            .map(|tier| (tier.profile.as_str().to_owned(), tier.size_gib))
            .collect();
        assert_eq!(
            sizes,
            [
                ("4gb".to_owned(), 4),
                ("8gb".to_owned(), 8),
                ("12gb".to_owned(), 12),
                ("16gb".to_owned(), 16),
                ("32gb".to_owned(), 32),
            ]
        );
        for (name, size) in &sizes {
            assert_eq!(name, &format!("{size}gb"));
        }
    }

    #[test]
    fn a_split_model_is_loaded_from_its_first_part() {
        let manifest = Manifest::bundled().unwrap();
        let profiles = size_profiles(&manifest);
        let big = profiles.iter().find(|p| p.name.as_str() == "32gb").unwrap();
        assert!(big.model.ends_with("-00001-of-00003.gguf"), "{}", big.model);
        assert_eq!(
            manifest.model("qwen4-35b-a3b-q4-k-m").unwrap().files.len(),
            3
        );
    }

    #[test]
    fn the_model_step_lists_each_rung_with_what_the_research_note_says() {
        // The names, the download bytes (model and vision projector), the
        // video memory at 32k with vision and what it does best come from
        // the research note of JAR-253; the sizes from `models.lock`.
        let manifest = Manifest::bundled().unwrap();
        let models = models(&manifest);

        let rows: Vec<_> = models
            .iter()
            .map(|model| {
                (
                    model.profile.as_str().to_owned(),
                    model.name.clone(),
                    model.download_bytes,
                    model.vram_mib,
                    model.card_gib,
                    model.strength,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "4gb".to_owned(),
                    "Qwen3.5-4B".to_owned(),
                    2_740_937_888 + 672_423_616,
                    4_301,
                    4,
                    ModelStrength::ToolUse
                ),
                (
                    "8gb".to_owned(),
                    "Qwen3.5-9B".to_owned(),
                    5_680_522_464 + 918_166_080,
                    6_861,
                    8,
                    ModelStrength::Balanced
                ),
                (
                    "12gb".to_owned(),
                    "Qwen3.5-9B".to_owned(),
                    9_527_502_048 + 918_166_080,
                    10_035,
                    12,
                    ModelStrength::Precision
                ),
                (
                    "16gb".to_owned(),
                    "Qwen3.8-27B".to_owned(),
                    13_146_393_504 + 927_607_488,
                    14_848,
                    16,
                    ModelStrength::LargeDense
                ),
                (
                    "32gb".to_owned(),
                    "Qwen4-35B-A3B".to_owned(),
                    10_948_032 + 27_989_660_224 + 4_897_230_240 + 614_194_208,
                    21_709,
                    32,
                    ModelStrength::MostCapable
                ),
            ]
        );
        // The GiB the research note gives, in tenths, is what the MiB holds.
        for (model, tenths) in models.iter().zip([42, 67, 98, 145, 212]) {
            assert_eq!(
                (u64::from(model.vram_mib) * 10 + 512) / 1024,
                tenths,
                "{}",
                model.profile
            );
        }
        // The core judges the card; the catalogue itself accuses no model.
        assert!(models.iter().all(|model| model.fits));
    }

    #[test]
    fn a_tier_missing_from_the_manifest_is_left_out_of_the_model_step() {
        let manifest = Manifest::from_toml("version = 1").unwrap();
        assert_eq!(models(&manifest), Vec::new());
    }

    #[test]
    fn a_brought_gguf_is_a_profile_read_where_it_is() {
        let profile = custom_profile("/home/me/models/mon-modele.gguf");

        assert_eq!(profile.name.as_str(), CUSTOM_PROFILE);
        assert_eq!(profile.model, "mon-modele.gguf");
        assert_eq!(
            profile.model_path.as_deref(),
            Some("/home/me/models/mon-modele.gguf")
        );
        assert!(profile.model_id.is_none() && profile.mmproj_id.is_none());
        assert!(profile.local);
    }

    #[test]
    fn the_brought_gguf_sits_beside_the_catalogue_and_can_be_the_active_one() {
        let manifest = Manifest::bundled().unwrap();
        let saved = SavedProfiles {
            profiles: Vec::new(),
            active: Some(ModelProfileId::new(CUSTOM_PROFILE)),
        };

        let seeded = or_catalogue(saved, &manifest, Some("/models/mine.gguf"));

        assert_eq!(seeded.profiles.len(), TIERS.len() + 1);
        assert_eq!(seeded.active, Some(ModelProfileId::new(CUSTOM_PROFILE)));
        assert_eq!(
            seeded.profiles.last().unwrap().model_path.as_deref(),
            Some("/models/mine.gguf")
        );
        // A file of the user's own profiles keeps the catalogue out; the
        // brought file still sits beside it.
        let mine = SavedProfiles {
            profiles: vec![size_profiles(&manifest).remove(0)],
            active: None,
        };
        let with_custom = or_catalogue(mine.clone(), &manifest, Some("/models/mine.gguf"));
        assert_eq!(with_custom.profiles.len(), 2);
        assert_eq!(
            with_custom.profiles.last().unwrap().name.as_str(),
            CUSTOM_PROFILE
        );
        assert_eq!(with_custom.active, mine.active);
    }
}
