//! Tests of the language catalogue: its links to `models.lock`, the
//! profiles of a first start, the journey's rows and the GGUF a user brings.

use jarvis_protocol::ModelPart;

use super::{
    CUSTOM_PROFILE, DEFAULT_PROFILE, Manifest, ModelProfile, ModelProfileId, ModelStrength, Path,
    ProfileOrigin, RecognitionModel, SavedProfiles, TIERS, Thinking, advised_sampling,
    custom_profile, download_bytes, missing, models, or_catalogue, size_profiles, tiers,
    tool_search_model,
};
use jarvis_protocol::WantedModels;

/// The retired profiles of the catalogue: a user who recorded one keeps it.
const RETIRED: [&str; 2] = ["12gb", "16gb-qwen4"];

fn chosen(name: &str) -> ModelProfileId {
    ModelProfileId::new(name)
}

/// The profile of every tier, the retired ones included.
fn every_profile(manifest: &Manifest) -> Vec<ModelProfile> {
    TIERS
        .iter()
        .filter_map(|tier| {
            size_profiles(manifest, Some(&chosen(tier.name)))
                .into_iter()
                .find(|profile| profile.name.as_str() == tier.name)
        })
        .collect()
}

#[test]
fn every_size_links_to_a_language_entry_and_a_vision_entry_of_the_real_lock() {
    let manifest = Manifest::bundled().unwrap();

    let profiles = every_profile(&manifest);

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

    assert_eq!(seeded.profiles.len(), 5);
    assert_eq!(seeded.active, Some(ModelProfileId::new(DEFAULT_PROFILE)));
}

#[test]
fn a_profile_of_the_user_keeps_the_catalogue_out() {
    let manifest = Manifest::bundled().unwrap();
    let mine = size_profiles(&manifest, None).remove(0);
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
fn the_catalogue_names_each_tier_once() {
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
    let retired: Vec<_> = TIERS
        .iter()
        .filter(|tier| tier.retired)
        .map(|tier| tier.name)
        .collect();
    assert_eq!(retired, RETIRED);
}

#[test]
fn five_models_are_offered_each_name_once() {
    let manifest = Manifest::bundled().unwrap();

    let names: Vec<_> = models(&manifest, None)
        .into_iter()
        .map(|model| model.name)
        .collect();

    assert_eq!(
        names,
        [
            "Qwen3.5-4B",
            "Qwen3.5-9B",
            "Qwen3.8-27B",
            "Qwen4-35B-A3B",
            "Muse-Glimmer-1.5-30B",
        ]
    );
}

#[test]
fn a_retired_profile_is_offered_to_the_user_who_recorded_it_and_to_no_one_else() {
    let manifest = Manifest::bundled().unwrap();
    let profile_names = |chosen: Option<&ModelProfileId>| -> Vec<String> {
        size_profiles(&manifest, chosen)
            .into_iter()
            .map(|profile| profile.name.as_str().to_owned())
            .collect()
    };
    let model_names = |chosen: Option<&ModelProfileId>| -> Vec<String> {
        models(&manifest, chosen)
            .into_iter()
            .map(|model| model.profile.as_str().to_owned())
            .collect()
    };

    for retired in RETIRED {
        let id = chosen(retired);
        let other = chosen("8gb");
        for names in [profile_names(None), profile_names(Some(&other))] {
            assert!(!names.iter().any(|name| name == retired), "{retired}");
        }
        for names in [model_names(None), model_names(Some(&other))] {
            assert!(!names.iter().any(|name| name == retired), "{retired}");
        }
        for names in [profile_names(Some(&id)), model_names(Some(&id))] {
            assert_eq!(names.len(), 6, "{retired}");
            assert!(names.iter().any(|name| name == retired), "{retired}");
        }
    }
    // What proposes a model never reads the choice.
    let proposed: Vec<_> = tiers(&manifest)
        .into_iter()
        .map(|tier| tier.profile.as_str().to_owned())
        .collect();
    assert!(
        RETIRED
            .iter()
            .all(|retired| !proposed.iter().any(|name| name == retired))
    );
}

#[test]
fn a_recorded_retired_choice_keeps_its_model_and_stays_active() {
    let manifest = Manifest::bundled().unwrap();
    for (retired, model_id) in [
        ("12gb", "qwen3.5-9b-q8-0"),
        ("16gb-qwen4", "qwen4-35b-a3b-gsq-iq3-xxs"),
    ] {
        let saved = SavedProfiles {
            profiles: Vec::new(),
            active: Some(chosen(retired)),
        };

        let seeded = or_catalogue(saved, &manifest, None);

        assert_eq!(seeded.active, Some(chosen(retired)), "{retired}");
        let kept = seeded
            .profiles
            .iter()
            .find(|profile| profile.name.as_str() == retired)
            .unwrap();
        assert_eq!(kept.origin.catalogue_ids().unwrap().0, model_id);
    }
}

#[test]
fn without_that_choice_a_first_start_lists_no_retired_profile() {
    let manifest = Manifest::bundled().unwrap();
    let saved = SavedProfiles {
        profiles: Vec::new(),
        active: Some(chosen("16gb")),
    };

    let seeded = or_catalogue(saved, &manifest, None);

    assert!(
        seeded
            .profiles
            .iter()
            .all(|profile| !RETIRED.contains(&profile.name.as_str()))
    );
    assert_eq!(seeded.active, Some(chosen("16gb")));
}

#[test]
fn a_tier_missing_from_the_manifest_is_left_out() {
    let manifest = Manifest::from_toml("version = 1").unwrap();
    assert_eq!(size_profiles(&manifest, None), Vec::new());
    assert_eq!(tiers(&manifest), Vec::new());
}

#[test]
fn the_journey_proposes_from_the_catalogues_own_card_sizes() {
    // One rung per model (ADR-0243), the profile of the two 24 GB ones
    // still named `32gb` so a recorded choice keeps its model (ADR-0243).
    // The onboarding's rule reads these, never a list of its own; the
    // core's `tiers()` test repeats them.
    let sizes: Vec<_> = tiers(&Manifest::bundled().unwrap())
        .into_iter()
        .map(|tier| (tier.profile.as_str().to_owned(), tier.size_gib.get()))
        .collect();
    assert_eq!(
        sizes,
        [
            ("4gb".to_owned(), 4),
            ("8gb".to_owned(), 8),
            ("16gb".to_owned(), 16),
            ("32gb".to_owned(), 24),
            ("32gb-glimmer".to_owned(), 24),
        ]
    );
}

#[test]
fn a_split_model_is_loaded_from_its_first_part() {
    let manifest = Manifest::bundled().unwrap();
    let profiles = size_profiles(&manifest, None);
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
    // the catalogue's research note (ADR-0243); the sizes from `models.lock`.
    let manifest = Manifest::bundled().unwrap();
    let models = models(&manifest, None);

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
                24,
                ModelStrength::MostCapable
            ),
            (
                "32gb-glimmer".to_owned(),
                "Muse-Glimmer-1.5-30B".to_owned(),
                19_246_235_712 + 2_055_298_080,
                22_016,
                24,
                ModelStrength::DenseCapable
            ),
        ]
    );
    // The GiB the research note gives, in tenths, is what the MiB holds.
    for (model, tenths) in models.iter().zip([42, 67, 145, 212, 215]) {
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
fn a_retired_choice_keeps_the_row_it_had() {
    let manifest = Manifest::bundled().unwrap();
    let row = |retired: &str| {
        let id = chosen(retired);
        let model = models(&manifest, Some(&id))
            .into_iter()
            .find(|model| model.profile == id)
            .unwrap();
        (
            model.name,
            model.download_bytes.get(),
            model.vram_mib.get(),
            model.card_gib.get(),
            model.strength,
        )
    };

    assert_eq!(
        row("12gb"),
        (
            "Qwen3.5-9B".to_owned(),
            9_527_502_048 + 918_166_080,
            10_035,
            12,
            ModelStrength::Precision
        )
    );
    assert_eq!(
        row("16gb-qwen4"),
        (
            "Qwen4-35B-A3B".to_owned(),
            15_537_914_144 + 21_760_487_616 + 614_194_208,
            15_360,
            16,
            ModelStrength::FastLarge
        )
    );
}

#[test]
fn a_tier_missing_from_the_manifest_is_left_out_of_the_model_step() {
    let manifest = Manifest::from_toml("version = 1").unwrap();
    assert_eq!(models(&manifest, None), Vec::new());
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

    assert_eq!(seeded.profiles.len(), 5 + 1);
    assert_eq!(seeded.active, Some(ModelProfileId::new(CUSTOM_PROFILE)));
    assert_eq!(
        seeded.profiles.last().unwrap().origin.brought_path(),
        Some("/models/mine.gguf")
    );
    // A file of the user's own profiles keeps the catalogue out; the
    // brought file still sits beside it.
    let mine = SavedProfiles {
        profiles: vec![size_profiles(&manifest, None).remove(0)],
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

#[test]
fn a_first_launch_counts_only_the_light_recognition_model() {
    let manifest = Manifest::bundled().unwrap();
    let every: u64 = manifest
        .needed()
        .filter(|(_, part)| !matches!(part, ModelPart::Language | ModelPart::Vision))
        .flat_map(|(model, _)| &model.files)
        .map(|file| file.size)
        .sum();
    let chosen_later: u64 = RecognitionModel::ALL
        .iter()
        .filter(|model| **model != RecognitionModel::Light)
        .filter_map(|model| download_bytes(&manifest, model.model_id()))
        .sum();
    assert!(chosen_later > 0);
    let empty = tempfile::tempdir().unwrap();
    let missing = missing(&manifest, empty.path());
    assert_eq!(missing.common, every - chosen_later);
    let others: u64 = missing.recognition.iter().map(|(_, bytes)| bytes).sum();
    assert_eq!(others, chosen_later);
}

#[test]
fn the_bundled_manifest_names_the_tools_search_in_one_file() {
    let manifest = Manifest::bundled().unwrap();
    let (id, file) = tool_search_model(&manifest).unwrap();
    let model = manifest.model(id).unwrap();
    assert_eq!(model.files.len(), 1);
    assert_eq!(Path::new(file).extension().unwrap(), "gguf");
}

#[test]
fn a_model_the_folder_holds_is_not_missing_and_another_one_counts_for_nothing() {
    let manifest = Manifest::bundled().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let wanted = WantedModels {
        profile: Some(ModelProfileId::new("8gb")),
        recognition: RecognitionModel::Light,
    };
    let needed = |dest: &Path| missing(&manifest, dest).needed(&wanted).unwrap();
    let all = needed(dest.path());
    let install = |id: &str| {
        let model = manifest.model(id).unwrap();
        let dir = model.dir_in(dest.path());
        std::fs::create_dir_all(&dir).unwrap();
        for file in &model.files {
            let placed = std::fs::File::create(dir.join(&file.name)).unwrap();
            placed.set_len(file.size).unwrap();
        }
    };

    install("qwen3.5-4b-mmproj");
    assert_eq!(needed(dest.path()), all, "another profile's model");
    install("qwen3.5-9b-mmproj");
    assert_eq!(
        needed(dest.path()),
        all - download_bytes(&manifest, "qwen3.5-9b-mmproj").unwrap()
    );
}

#[test]
fn every_model_of_the_catalogue_has_its_authors_sampling() {
    for tier in &TIERS {
        for thinking in [Thinking::Off, Thinking::Unlimited] {
            assert!(
                advised_sampling(tier.name, thinking).is_some(),
                "{}",
                tier.name
            );
        }
    }
    let drawn = |profile, thinking| {
        let values = advised_sampling(profile, thinking).unwrap();
        (values.temperature, values.top_k, values.presence_penalty)
    };
    assert_eq!(drawn("8gb", Thinking::Off), (0.7, 20, 1.5));
    assert_eq!(drawn("8gb", Thinking::Unlimited), (1.0, 20, 1.5));
    assert_eq!(drawn("16gb", Thinking::Unlimited), (1.0, 20, 0.0));
    assert_eq!(drawn("32gb-glimmer", Thinking::Off), (1.0, 64, 0.0));
}

#[test]
fn a_model_the_user_brought_keeps_the_servers_sampling() {
    assert_eq!(advised_sampling(CUSTOM_PROFILE, Thinking::Off), None);
}
