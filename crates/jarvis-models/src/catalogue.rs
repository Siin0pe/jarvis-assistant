//! The profiles of the language catalogue, one per GPU memory size
//! (JAR-253, ADR-0071): each names the `models.lock` entries of its model
//! and of its vision projector, and the application installs those of the
//! selected profile only.
//!
//! The picks come from the research of 2026-12-09 and are **to be confirmed
//! by the S1 spike (JAR-41)**.

use jarvis_protocol::{CatalogueTier, ModelProfile, ModelProfileId, ProfileKind, SavedProfiles};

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
}

const TIERS: [Tier; 5] = [
    Tier {
        name: "4gb",
        kind: ProfileKind::Light,
        model_id: "qwen3.5-4b-q4-k-m",
        mmproj_id: "qwen3.5-4b-mmproj",
        // The model uses 4.2 GiB with vision at 32k.
        size_gib: 4,
    },
    Tier {
        name: "8gb",
        kind: ProfileKind::Light,
        model_id: "qwen3.5-9b-q4-k-m",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 6.7 GiB with vision at 32k.
        size_gib: 8,
    },
    Tier {
        name: "12gb",
        kind: ProfileKind::Light,
        model_id: "qwen3.5-9b-q8-0",
        mmproj_id: "qwen3.5-9b-mmproj",
        // The model uses 9.8 GiB with vision at 32k.
        size_gib: 12,
    },
    Tier {
        name: "16gb",
        kind: ProfileKind::Standard,
        model_id: "qwen3.8-27b-ud-q3-k-xl",
        mmproj_id: "qwen3.8-27b-mmproj",
        // The model uses 14.5 GiB with vision at 32k.
        size_gib: 16,
    },
    Tier {
        name: "32gb",
        kind: ProfileKind::Standard,
        model_id: "qwen4-35b-a3b-q4-k-m",
        mmproj_id: "qwen4-35b-a3b-mmproj",
        // The model uses 21.2 GiB with vision at 32k.
        size_gib: 32,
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

/// `saved` as read from `config.toml`, or, when it holds no profile (a
/// first start), the catalogue with [`DEFAULT_PROFILE`] active. The catalogue
/// is not written to the file: the user's own profiles replace it whole.
#[must_use]
pub fn or_catalogue(saved: SavedProfiles, manifest: &Manifest) -> SavedProfiles {
    if !saved.profiles.is_empty() {
        return saved;
    }
    let profiles = size_profiles(manifest);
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

        let seeded = or_catalogue(saved, &manifest);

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

        assert_eq!(or_catalogue(saved.clone(), &manifest), saved);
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
            or_catalogue(saved(chosen.clone()), &manifest).active,
            chosen
        );
        assert_eq!(
            or_catalogue(saved(Some(ModelProfileId::new("local"))), &manifest).active,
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
}
