//! Tests of the language catalogue: its links to `models.lock`, the
//! profiles of a first start, the journey's rows and the GGUF a user brings.

use jarvis_protocol::ModelPart;

use super::*;

#[test]
fn every_size_links_to_a_language_entry_and_a_vision_entry_of_the_real_lock() {
    let manifest = Manifest::bundled().unwrap();

    let profiles = size_profiles(&manifest);

    assert_eq!(profiles.len(), TIERS.len(), "a tier has no entry");
    for profile in &profiles {
        let (model_id, mmproj_id) = profile.origin.catalogue_ids().unwrap();
        let model = manifest.model(model_id).unwrap();
        let mmproj = manifest.model(mmproj_id.unwrap()).unwrap();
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
    assert_eq!(
        names,
        [
            "4gb",
            "8gb",
            "12gb",
            "16gb-qwen4",
            "16gb",
            "32gb",
            "32gb-glimmer",
        ]
    );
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
        .map(|tier| (tier.profile.as_str().to_owned(), tier.size_gib.get()))
        .collect();
    assert_eq!(
        sizes,
        [
            ("4gb".to_owned(), 4),
            ("8gb".to_owned(), 8),
            ("12gb".to_owned(), 12),
            ("16gb-qwen4".to_owned(), 16),
            ("16gb".to_owned(), 16),
            ("32gb".to_owned(), 32),
            ("32gb-glimmer".to_owned(), 32),
        ]
    );
    // The name starts with the card size; a second model for one size
    // says which after it (ADR-0087).
    for (name, size) in &sizes {
        assert!(name.starts_with(&format!("{size}gb")), "{name}");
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
    // the catalogue's research note (ADR-0071); the sizes from `models.lock`.
    let manifest = Manifest::bundled().unwrap();
    let models = models(&manifest);

    let rows: Vec<_> = models
        .iter()
        .map(|model| {
            (
                model.profile.as_str().to_owned(),
                model.name.clone(),
                model.download_bytes.get(),
                model.vram_mib.get(),
                model.card_gib.get(),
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
                "16gb-qwen4".to_owned(),
                "Qwen4-35B-A3B".to_owned(),
                15_537_914_144 + 21_760_487_616 + 614_194_208,
                15_360,
                16,
                ModelStrength::FastLarge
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
            (
                "32gb-glimmer".to_owned(),
                "Muse-Glimmer-1.5-30B".to_owned(),
                19_246_235_712 + 2_055_298_080,
                22_016,
                32,
                ModelStrength::DenseCapable
            ),
        ]
    );
    // The GiB the research note gives, in tenths, is what the MiB holds.
    for (model, tenths) in models.iter().zip([42, 67, 98, 150, 145, 212, 215]) {
        assert_eq!(
            (u64::from(model.vram_mib.get()) * 10 + 512) / 1024,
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
        profile.origin,
        ProfileOrigin::Brought {
            model_path: "/home/me/models/mon-modele.gguf".into(),
        }
    );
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
        seeded.profiles.last().unwrap().origin.brought_path(),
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
