use super::{
    Bytes, CatalogueModel, CatalogueTier, ContextSize, Facts, GraphicsCard, Hardware, JourneyStart,
    MINIMUM_DRIVER_MAJOR, Mib, ModelProfileId, OnboardingProgress, OnboardingStep,
    RecognitionModel, below_smallest_tier, brought_model_max_mib, context_size, downloads_allowed,
    driver_too_old, fits, folder_may_change, initial, language_model_wanted, machine, may_finish,
    may_leave, proposals, propose_profile, recommended_recognition,
};

const READY: Facts = Facts {
    profile_chosen: true,
    models_ready: true,
};
const NOTHING: Facts = Facts {
    profile_chosen: false,
    models_ready: false,
};

#[test]
fn a_missing_key_opens_the_journey_at_its_start_and_done_keeps_it_closed() {
    let start = |step, open| JourneyStart { step, open };
    assert_eq!(initial(None), start(OnboardingStep::Folder, true));
    assert_eq!(
        initial(Some(OnboardingProgress::Step(OnboardingStep::Voice))),
        start(OnboardingStep::Voice, true)
    );
    assert!(!initial(Some(OnboardingProgress::Done)).open);
}

#[test]
fn the_language_model_is_wanted_from_the_step_after_the_model_choice() {
    let at = |step| language_model_wanted(Some(OnboardingProgress::Step(step)));
    assert!(!language_model_wanted(None));
    for step in [
        OnboardingStep::Folder,
        OnboardingStep::Welcome,
        OnboardingStep::Machine,
        OnboardingStep::Model,
    ] {
        assert!(!at(step), "{step}");
    }
    for step in [
        OnboardingStep::Voice,
        OnboardingStep::Microphone,
        OnboardingStep::Download,
        OnboardingStep::Ready,
    ] {
        assert!(at(step), "{step}");
    }
    assert!(language_model_wanted(Some(OnboardingProgress::Done)));
}

#[test]
fn no_download_starts_before_the_folder_step_is_left() {
    assert!(!downloads_allowed(None));
    assert!(!downloads_allowed(Some(OnboardingProgress::Step(
        OnboardingStep::Folder
    ))));
    for step in [
        OnboardingStep::Welcome,
        OnboardingStep::Machine,
        OnboardingStep::Model,
        OnboardingStep::Voice,
        OnboardingStep::Microphone,
        OnboardingStep::Download,
        OnboardingStep::Ready,
    ] {
        assert!(
            downloads_allowed(Some(OnboardingProgress::Step(step))),
            "{step}"
        );
    }
    assert!(downloads_allowed(Some(OnboardingProgress::Done)));
}

#[test]
fn the_folder_changes_only_on_a_first_run_before_any_download() {
    let past = Some(OnboardingProgress::Step(OnboardingStep::Welcome));
    assert!(folder_may_change(true, false, None));
    assert!(!folder_may_change(true, false, past));
    assert!(!folder_may_change(
        true,
        true,
        Some(OnboardingProgress::Done)
    ));
    assert!(!folder_may_change(false, false, None));
}

#[test]
fn each_step_is_left_on_its_own_condition() {
    assert!(may_leave(OnboardingStep::Folder, NOTHING).is_ok());
    assert!(may_leave(OnboardingStep::Welcome, NOTHING).is_ok());
    assert!(may_leave(OnboardingStep::Machine, NOTHING).is_ok());
    assert!(may_leave(OnboardingStep::Voice, NOTHING).is_ok());
    assert!(may_leave(OnboardingStep::Model, NOTHING).is_err());
    assert!(may_leave(OnboardingStep::Model, READY).is_ok());
    assert!(may_leave(OnboardingStep::Microphone, NOTHING).is_ok());
    assert!(may_leave(OnboardingStep::Download, NOTHING).is_err());
    assert!(may_leave(OnboardingStep::Download, READY).is_ok());
    assert!(may_leave(OnboardingStep::Ready, READY).is_err());
}

#[test]
fn the_journey_ends_from_its_last_step_with_the_models_ready() {
    assert!(may_finish(OnboardingStep::Ready, READY).is_ok());
    assert!(may_finish(OnboardingStep::Ready, NOTHING).is_err());
    assert!(may_finish(OnboardingStep::Download, READY).is_err());
}

/// The catalogue's tiers with the size of the card each is for, as
/// `jarvis-models` reads them from `models.lock` (ADR-0071, ADR-0123); its
/// own test holds these numbers. The retired profiles are not in it.
fn tiers() -> Vec<CatalogueTier> {
    [
        ("4gb", 4),
        ("8gb", 8),
        ("16gb", 16),
        ("32gb", 24),
        ("32gb-glimmer", 24),
    ]
    .into_iter()
    .map(|(name, size_gib)| CatalogueTier {
        profile: ModelProfileId::new(name),
        size_gib: jarvis_protocol::Gib::new(size_gib),
    })
    .collect()
}

fn proposed(vram_mib: Option<u32>) -> Option<String> {
    propose_profile(vram_mib.map(Mib::new), &tiers()).map(|profile| profile.as_str().to_owned())
}

#[test]
fn the_largest_tier_the_memory_reaches_is_proposed_at_its_boundaries() {
    // Below the smallest tier: the smallest, said too small.
    assert_eq!(proposed(Some(3_583)).as_deref(), Some("4gb"));
    assert!(below_smallest_tier(Some(Mib::new(3_583)), &tiers()));
    assert_eq!(proposed(Some(4_095)).as_deref(), Some("4gb"));
    assert!(below_smallest_tier(Some(Mib::new(4_095)), &tiers()));
    assert_eq!(proposed(Some(4_096)).as_deref(), Some("4gb"));
    assert!(!below_smallest_tier(Some(Mib::new(4_096)), &tiers()));
    // A card is counted in whole GiB, rounded: 7 679 MiB is 7 GiB and
    // 7 680 is 8, as 16 303 MiB is the 16 GiB of an RTX 5080.
    assert_eq!(proposed(Some(7_679)).as_deref(), Some("4gb"));
    assert_eq!(proposed(Some(7_680)).as_deref(), Some("8gb"));
    assert_eq!(proposed(Some(11_775)).as_deref(), Some("8gb"));
    assert_eq!(proposed(Some(11_776)).as_deref(), Some("8gb"));
    assert_eq!(proposed(Some(15_871)).as_deref(), Some("8gb"));
    assert_eq!(proposed(Some(15_872)).as_deref(), Some("16gb"));
    assert_eq!(proposed(Some(16_303)).as_deref(), Some("16gb"));
    // The two 24 GiB models: the first of the catalogue is proposed.
    assert_eq!(proposed(Some(24_063)).as_deref(), Some("16gb"));
    assert_eq!(proposed(Some(24_064)).as_deref(), Some("32gb"));
    assert_eq!(proposed(Some(24_576)).as_deref(), Some("32gb"));
    // 32 GiB is no tier: the largest rung it reaches is 24 GiB.
    assert_eq!(proposed(Some(32_255)).as_deref(), Some("32gb"));
    assert_eq!(proposed(Some(32_256)).as_deref(), Some("32gb"));
    assert_eq!(proposed(Some(32_760)).as_deref(), Some("32gb"));
}

#[test]
fn the_cards_the_human_named_get_the_tier_of_their_size() {
    // 6 GB, 8 GB, 10 GB, 12 GB (the 12 GB profile is retired: the 8 GB
    // model is the largest that fits), 16 GB (an RTX 5080 reports 16 303
    // MiB), 24 GB, 32 GB.
    for (vram_mib, expected) in [
        (6_144, "4gb"),
        (8_192, "8gb"),
        (10_240, "8gb"),
        (12_288, "8gb"),
        (16_303, "16gb"),
        (24_576, "32gb"),
        (32_760, "32gb"),
    ] {
        assert_eq!(
            proposed(Some(vram_mib)).as_deref(),
            Some(expected),
            "{vram_mib} MiB"
        );
    }
}

#[test]
fn the_proposal_for_8_12_16_24_and_32_gb_cards_is_one_of_the_five_models() {
    // The memory each size of card reports (an 8 GB card 8 188 MiB, a 12 GB
    // one 12 282, an RTX 5080 16 303, an RTX 4090 24 564, an RTX 5090
    // 32 607), and the model proposed with the others on offer.
    for (card_gb, vram_mib, expected) in [
        (8, 8_188, "8gb"),
        (12, 12_282, "8gb"),
        (16, 16_303, "16gb"),
        (24, 24_564, "32gb"),
        (32, 32_607, "32gb"),
    ] {
        assert_eq!(
            proposed(Some(vram_mib)).as_deref(),
            Some(expected),
            "{card_gb} GB"
        );
    }
    // A retired profile is never proposed, whatever the card.
    for vram_mib in (4..=64).map(|gib| gib * 1_024) {
        let proposal = proposed(Some(vram_mib)).unwrap();
        assert!(!["12gb", "16gb-qwen4"].contains(&proposal.as_str()));
    }
}

#[test]
fn no_card_or_unknown_memory_still_proposes_the_smallest_and_accuses_nobody() {
    assert_eq!(proposed(None).as_deref(), Some("4gb"));
    assert!(!below_smallest_tier(None, &tiers()));
    let machine = machine(None, Hardware::default(), &tiers());
    assert!(machine.card.is_none());
    assert!(!machine.driver_too_old);
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("4gb")));
    assert!(!machine.below_smallest_tier);
    // A catalogue with no tier proposes nothing.
    assert_eq!(propose_profile(Some(Mib::new(32_760)), &[]), None);
}

#[test]
fn a_driver_older_than_the_cuda_build_is_flagged_and_an_unreadable_one_is_not() {
    assert!(driver_too_old("570.86"));
    assert!(driver_too_old("579.99"));
    assert!(!driver_too_old("580"));
    assert!(!driver_too_old("580.65.06"));
    assert!(!driver_too_old("999.1"));
    // Not a version: shown as the driver gave it, never accused.
    assert!(!driver_too_old(""));
    assert!(!driver_too_old("unknown"));
}

#[test]
fn the_machine_carries_the_card_the_driver_and_the_proposal() {
    let card = GraphicsCard {
        backend: jarvis_protocol::GpuBackend::Cuda,
        name: Some("NVIDIA GeForce RTX 5080".to_owned()),
        vram_total_mib: Some(jarvis_protocol::Mib::new(16_303)),
        vram_free_mib: Some(jarvis_protocol::Mib::new(14_100)),
        driver_version: Some("570.86".to_owned()),
    };

    let machine = machine(Some(card.clone()), Hardware::default(), &tiers());

    assert_eq!(machine.card, Some(card));
    assert_eq!(machine.driver_minimum, MINIMUM_DRIVER_MAJOR);
    assert!(machine.driver_too_old);
    assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
    assert!(!machine.below_smallest_tier);
}

#[test]
fn a_brought_model_may_fill_the_card_less_the_room_fit_leaves_free() {
    assert_eq!(
        brought_model_max_mib(Some(Mib::new(16_303))),
        Some(Mib::new(15_279))
    );
    assert_eq!(
        brought_model_max_mib(Some(Mib::new(8_187))),
        Some(Mib::new(7_163))
    );
    // A card smaller than the room left free warns on any file.
    assert_eq!(
        brought_model_max_mib(Some(Mib::new(512))),
        Some(Mib::new(0))
    );
    // Memory unknown: no warning.
    assert_eq!(brought_model_max_mib(None), None);
}

fn model(profile: &str, card_gib: u32) -> CatalogueModel {
    CatalogueModel {
        profile: ModelProfileId::new(profile),
        name: profile.to_owned(),
        download_bytes: jarvis_protocol::Bytes::new(0),
        vram_mib: jarvis_protocol::Mib::new(0),
        context_bytes_per_token: jarvis_protocol::Bytes::new(0),
        card_gib: jarvis_protocol::Gib::new(card_gib),
        strength: jarvis_protocol::ModelStrength::Balanced,
        fits: true,
        fits_disk: true,
    }
}

#[test]
fn the_proposals_go_from_the_card_s_model_to_the_lightest() {
    let from = |proposed: &str| -> Vec<String> {
        proposals(&ModelProfileId::new(proposed), &tiers())
            .iter()
            .map(|profile| profile.as_str().to_owned())
            .collect()
    };
    assert_eq!(from("16gb"), ["16gb", "8gb", "4gb"]);
    assert_eq!(from("32gb"), ["32gb", "32gb-glimmer", "16gb", "8gb", "4gb"]);
    assert_eq!(from("4gb"), ["4gb"]);
    // A profile outside the tiers stays alone.
    assert_eq!(from("other"), ["other"]);
}

#[test]
fn a_model_fits_the_card_its_tier_is_for_and_the_proposed_one_always_does() {
    let card = |mib: u32| {
        machine(
            Some(GraphicsCard {
                backend: jarvis_protocol::GpuBackend::Cuda,
                name: Some("NVIDIA GeForce RTX 5080".to_owned()),
                vram_total_mib: Some(Mib::new(mib)),
                vram_free_mib: None,
                driver_version: Some("580.65.06".to_owned()),
            }),
            Hardware::default(),
            &tiers(),
        )
    };
    let at = |mib| card(mib);

    // A 16 GiB card: 4, 8 and 16 fit, 24 does not.
    assert!(fits(&model("4gb", 4), Some(&at(16_303))));
    assert!(fits(&model("8gb", 8), Some(&at(16_303))));
    assert!(fits(&model("16gb", 16), Some(&at(16_303))));
    assert!(!fits(&model("32gb", 24), Some(&at(16_303))));
    // A 3 GiB card proposes the smallest, which then runs on the
    // processor: it stays choosable, the larger tiers do not.
    assert!(fits(&model("4gb", 4), Some(&at(3_583))));
    assert!(!fits(&model("8gb", 8), Some(&at(3_583))));
    // No card: the proposed smallest alone accuses nobody else.
    let no_card = machine(None, Hardware::default(), &tiers());
    assert!(fits(&model("4gb", 4), Some(&no_card)));
    assert!(!fits(&model("8gb", 8), Some(&no_card)));
    // The card is not read yet: no model is refused.
    assert!(fits(&model("32gb", 24), None));
}

#[test]
fn a_large_model_fits_with_ram_offload_when_gpu_and_ram_suffice() {
    let at = |vram_mib: u32, ram_mib: u32| {
        machine(
            Some(GraphicsCard {
                backend: jarvis_protocol::GpuBackend::Cuda,
                name: Some("NVIDIA GeForce RTX 5080".to_owned()),
                vram_total_mib: Some(Mib::new(vram_mib)),
                vram_free_mib: None,
                driver_version: Some("580.65.06".to_owned()),
            }),
            Hardware {
                processor: None,
                memory_total_mib: Some(Mib::new(ram_mib)),
            },
            &tiers(),
        )
    };
    let mut glimmer = model("32gb-glimmer", 24);
    glimmer.vram_mib = Mib::new(22_016);
    let mut qwen4 = model("32gb", 24);
    qwen4.vram_mib = Mib::new(21_709);

    // 16 GiB GPU + 32 GiB RAM: 16 + (32 - 8) = 40 GiB >= 21.5 GiB.
    let mid = at(16_303, 32_768);
    assert!(fits(&glimmer, Some(&mid)));
    assert!(fits(&qwen4, Some(&mid)));
    assert_eq!(
        mid.proposed_profile,
        Some(ModelProfileId::new("16gb")),
        "the recommendation still prefers a model whole on the GPU"
    );

    // 8 GiB GPU + 16 GiB RAM: 8 + (16 - 8) = 16 GiB < 21.5 GiB.
    let tight = at(8_192, 16_384);
    assert!(!fits(&glimmer, Some(&tight)));
    assert!(!fits(&qwen4, Some(&tight)));

    // 4 GiB GPU + 64 GiB RAM: GPU below MIN_HYBRID_GPU_GIB (8 GiB).
    let small_gpu = at(4_096, 65_536);
    assert!(!fits(&glimmer, Some(&small_gpu)));
}

#[test]
fn of_two_tiers_for_one_card_size_the_first_of_the_catalogue_is_proposed() {
    // A 24 GB card (24,564 MiB, as a driver reports it) gets Qwen4, listed
    // first, never Muse-Glimmer beside it (ADR-0117).
    assert_eq!(proposed(Some(24_564)).as_deref(), Some("32gb"));
}

#[test]
fn the_machine_carries_the_processor_and_the_memory_the_system_gave() {
    let processor = jarvis_protocol::Processor {
        name: Some("AMD Ryzen 9 9950X 16-Core Processor".to_owned()),
        cores: Some(16),
        threads: Some(32),
        avx2: Some(true),
    };
    let hardware = Hardware {
        processor: Some(processor.clone()),
        memory_total_mib: Some(jarvis_protocol::Mib::new(65_536)),
    };

    let read = machine(None, hardware, &tiers());

    assert_eq!(read.processor, Some(processor));
    assert_eq!(read.memory_total_mib, Some(Mib::new(65_536)));
    assert_eq!(read.recommended_recognition, RecognitionModel::Medium);
    // Nothing given: nothing shown, never a zero.
    let unread = machine(None, Hardware::default(), &tiers());
    assert_eq!(unread.processor, None);
    assert_eq!(unread.memory_total_mib, None);
    assert_eq!(unread.recommended_recognition, RecognitionModel::Light);
}

#[test]
fn the_medium_recognition_model_is_recommended_on_a_processor_with_avx2() {
    let with = |avx2| jarvis_protocol::Processor {
        name: None,
        cores: Some(4),
        threads: Some(4),
        avx2,
    };
    assert_eq!(
        recommended_recognition(Some(&with(Some(true)))),
        RecognitionModel::Medium
    );
    // The i5-3470 reference machine: no AVX2, the delay of a second pass
    // not measured there.
    assert_eq!(
        recommended_recognition(Some(&with(Some(false)))),
        RecognitionModel::Light
    );
    assert_eq!(
        recommended_recognition(Some(&with(None))),
        RecognitionModel::Light
    );
    assert_eq!(recommended_recognition(None), RecognitionModel::Light);
}

/// The context Automatic gives a model using `vram_mib` at 32k and `per_token`
/// bytes of context, on a card of `card_mib`.
fn automatic(vram_mib: u32, per_token: u64, card_mib: Option<u32>) -> u32 {
    context_size(
        ContextSize::Automatic,
        Mib::new(vram_mib),
        Bytes::new(per_token),
        card_mib.map(Mib::new),
    )
}

#[test]
fn automatic_takes_128k_only_when_the_model_and_its_context_fit_the_card() {
    const SMALL: u32 = 32_768;
    const LARGE: u32 = 131_072;
    // The video memory NVML reports for cards of 8, 12, 16 and 24 GB.
    let cards = [8_188, 12_282, 16_303, 24_564];
    for (model, vram_mib, per_token, expected) in [
        ("4b", 4_301, 17_408, [LARGE, LARGE, LARGE, LARGE]),
        ("9b", 6_861, 17_408, [SMALL, LARGE, LARGE, LARGE]),
        ("9b q8", 10_035, 17_408, [SMALL, SMALL, LARGE, LARGE]),
        ("27b", 14_848, 34_816, [SMALL, SMALL, SMALL, LARGE]),
        ("35b iq3", 15_360, 10_880, [SMALL, SMALL, SMALL, LARGE]),
        ("35b", 21_709, 10_880, [SMALL, SMALL, SMALL, LARGE]),
        ("glimmer", 22_016, 7_072, [SMALL, SMALL, SMALL, LARGE]),
    ] {
        for (card, size) in cards.into_iter().zip(expected) {
            assert_eq!(
                automatic(vram_mib, per_token, Some(card)),
                size,
                "{model} on {card} MiB"
            );
        }
    }
}

#[test]
fn automatic_keeps_the_room_fit_leaves_free() {
    // 4 301 + 1 632 more at 128k + 1 024 free.
    assert_eq!(automatic(4_301, 17_408, Some(6_957)), 131_072);
    assert_eq!(automatic(4_301, 17_408, Some(6_956)), 32_768);
}

#[test]
fn automatic_keeps_32k_on_an_unknown_card() {
    assert_eq!(automatic(4_301, 17_408, None), 32_768);
}

#[test]
fn a_size_chosen_by_hand_is_kept_whatever_the_card() {
    for (choice, tokens) in [
        (ContextSize::K32, 32_768),
        (ContextSize::K128, 131_072),
        (ContextSize::K256, 262_144),
    ] {
        let size = context_size(
            choice,
            Mib::new(21_709),
            Bytes::new(10_880),
            Some(Mib::new(4_096)),
        );
        assert_eq!(size, tokens);
    }
}
