//! The rules of the first-launch journey that the human decided, and may
//! decide again (JAR-261, [ADR-0072]): every one is a function of this file,
//! so changing a decision is changing one function and its test, never the
//! service around them.
//!
//! [ADR-0072]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0072-onboarding-journey.md

use jarvis_protocol::{
    CatalogueModel, CatalogueTier, MINIMUM_DRIVER_MAJOR, MachineState, ModelProfileId, NvidiaCard,
    OnboardingProgress, OnboardingStep,
};

/// What the core knows of the machine when it judges a step.
#[derive(Debug, Clone, Copy)]
pub struct Facts {
    /// The active profile is written in `config.toml`.
    pub profile_chosen: bool,
    /// Every model of `models.state` is ready.
    pub models_ready: bool,
}

/// **Open point 1, decided 2026-12-09: no migration.** What `config.toml`
/// says when Jarvis starts: the step the journey opens on, and whether it
/// opens. A missing key is a journey never started, whatever else the file
/// holds (an install of an earlier version included): it opens once. A step
/// reopens on that step; `"done"` stays closed.
#[must_use]
pub fn initial(stored: Option<OnboardingProgress>) -> (OnboardingStep, bool) {
    match stored {
        None => (OnboardingStep::Welcome, true),
        Some(OnboardingProgress::Step(step)) => (step, true),
        Some(OnboardingProgress::Done) => (OnboardingStep::Ready, false),
    }
}

/// **Open point 2, decided 2026-12-09: the microphone step may be
/// passed** (« Passer »). The wake word then stays on its default
/// sensitivity and the microphone on the system's.
pub const MICROPHONE_MAY_BE_PASSED: bool = true;

/// **Open point 3, decided 2026-12-09: the language model downloads in the
/// background from step 3.** The first step after which the language model
/// and its vision projector are wanted: the user has chosen first, and the
/// download then runs while they do the next steps.
pub const LANGUAGE_MODEL_FROM: OnboardingStep = OnboardingStep::Voice;

/// Whether the language model is wanted, given what `config.toml` says: a
/// journey that is over wants it, and one that has reached
/// [`LANGUAGE_MODEL_FROM`]. A journey not started, or still before it,
/// downloads nothing big.
#[must_use]
pub fn language_model_wanted(stored: Option<OnboardingProgress>) -> bool {
    match stored {
        None => false,
        Some(OnboardingProgress::Done) => true,
        Some(OnboardingProgress::Step(step)) => step.index() >= LANGUAGE_MODEL_FROM.index(),
    }
}

/// Whether the user may leave `step` for the next one, or why not (the
/// reason is shown to them). Going back is always allowed and never asks.
///
/// # Errors
///
/// The reason the step cannot be left now.
pub fn may_leave(step: OnboardingStep, facts: Facts) -> Result<(), &'static str> {
    match step {
        // Welcome and the machine inform; no result blocks the journey.
        // The voice step accepts what is preselected.
        OnboardingStep::Welcome | OnboardingStep::Machine | OnboardingStep::Voice => Ok(()),
        OnboardingStep::Model if facts.profile_chosen => Ok(()),
        OnboardingStep::Model => Err("a model profile must be chosen first (profile.select)"),
        OnboardingStep::Microphone if MICROPHONE_MAY_BE_PASSED => Ok(()),
        OnboardingStep::Microphone => Err("the wake word must be heard first"),
        OnboardingStep::Download if facts.models_ready => Ok(()),
        OnboardingStep::Download => Err("the models are not all installed yet"),
        // The last step is left by `onboarding.finish`, not by a move.
        OnboardingStep::Ready => Err("this is the last step: finish the journey"),
    }
}

/// Whether a driver's version is older than the CUDA build's minimum
/// (JAR-262, [ADR-0070]). Only the major version counts (`580.65.06` is the
/// R580 branch). A version Jarvis cannot read is not accused: the user is
/// shown what the driver gave.
///
/// [ADR-0070]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0070-llama-server-cuda-sidecar.md
#[must_use]
pub fn driver_too_old(version: &str) -> bool {
    version
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|major| major.parse::<u32>().ok())
        .is_some_and(|major| major < MINIMUM_DRIVER_MAJOR)
}

/// The smallest tier of the catalogue, `None` when it holds none.
fn smallest_tier(tiers: &[CatalogueTier]) -> Option<&CatalogueTier> {
    tiers.iter().min_by_key(|tier| tier.size_gib)
}

/// The card's video memory in whole GiB, rounded to the nearest: a driver
/// reserves a little, so a card sold as 16 GiB reports 16,303 MiB.
fn whole_gib(vram_mib: u32) -> u32 {
    vram_mib.saturating_add(512) / 1024
}

/// The tier the catalogue proposes for a card of `vram_mib` of video memory
/// (JAR-262): the largest whose card size the memory reaches, so the room
/// the catalogue left for the desktop stays. The smallest tier when none
/// fits or when the memory is unknown (no card, or a driver that did not
/// give it), so the journey goes on; [`below_smallest_tier`] says the card
/// is too small.
#[must_use]
pub fn propose_profile(vram_mib: Option<u32>, tiers: &[CatalogueTier]) -> Option<ModelProfileId> {
    let smallest = smallest_tier(tiers)?;
    let fits = vram_mib.and_then(|total| {
        let gib = whole_gib(total);
        tiers
            .iter()
            .filter(|tier| tier.size_gib <= gib)
            .max_by_key(|tier| tier.size_gib)
    });
    Some(fits.unwrap_or(smallest).profile.clone())
}

/// The card's video memory is below the smallest tier of the catalogue
/// (JAR-262): the smallest model then runs partly on the processor.
#[must_use]
pub fn below_smallest_tier(vram_mib: Option<u32>, tiers: &[CatalogueTier]) -> bool {
    match (vram_mib, smallest_tier(tiers)) {
        (Some(total), Some(smallest)) => total < smallest.size_gib * 1024,
        _ => false,
    }
}

/// The model fits the card the core found (JAR-265): the catalogue's tier
/// for it is no larger than the card's memory, or it is the profile the
/// core proposes. The proposed one always fits: on a card below the
/// smallest tier, or on no card at all, it runs partly on the processor
/// (the machine step says so). `true` before the card was read, so a step
/// shown before detection accuses no model.
#[must_use]
pub fn fits(model: &CatalogueModel, machine: Option<&MachineState>) -> bool {
    let Some(machine) = machine else {
        return true;
    };
    if machine.proposed_profile.as_ref() == Some(&model.profile) {
        return true;
    }
    machine
        .card
        .as_ref()
        .and_then(|card| card.vram_total_mib)
        .is_some_and(|total| model.card_gib <= whole_gib(total))
}

/// What the core found of the machine (JAR-262): the card, whether its
/// driver is old enough to run the CUDA build, and the catalogue's proposal.
#[must_use]
pub fn machine(card: Option<NvidiaCard>, tiers: &[CatalogueTier]) -> MachineState {
    let vram_mib = card.as_ref().and_then(|card| card.vram_total_mib);
    MachineState {
        driver_minimum: MINIMUM_DRIVER_MAJOR,
        driver_too_old: card
            .as_ref()
            .and_then(|card| card.driver_version.as_deref())
            .is_some_and(driver_too_old),
        proposed_profile: propose_profile(vram_mib, tiers),
        below_smallest_tier: below_smallest_tier(vram_mib, tiers),
        card,
    }
}

/// Whether `onboarding.finish` may end a journey that is not a relaunch:
/// from the last step, and once the models are ready.
///
/// # Errors
///
/// The reason it cannot end now.
pub fn may_finish(step: OnboardingStep, facts: Facts) -> Result<(), &'static str> {
    if step != OnboardingStep::Ready {
        return Err("the journey ends from its last step");
    }
    if !facts.models_ready {
        return Err("the models are not all installed yet");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(initial(None), (OnboardingStep::Welcome, true));
        assert_eq!(
            initial(Some(OnboardingProgress::Step(OnboardingStep::Voice))),
            (OnboardingStep::Voice, true)
        );
        assert!(!initial(Some(OnboardingProgress::Done)).1);
    }

    #[test]
    fn the_language_model_is_wanted_from_the_step_after_the_model_choice() {
        let at = |step| language_model_wanted(Some(OnboardingProgress::Step(step)));
        assert!(!language_model_wanted(None));
        for step in [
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
    fn each_step_is_left_on_its_own_condition() {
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
    /// `jarvis-models` reads them from `models.lock` (ADR-0071); its own
    /// test holds these numbers.
    fn tiers() -> Vec<CatalogueTier> {
        [
            ("4gb", 4),
            ("8gb", 8),
            ("12gb", 12),
            ("16gb", 16),
            ("32gb", 32),
        ]
        .into_iter()
        .map(|(name, size_gib)| CatalogueTier {
            profile: ModelProfileId::new(name),
            size_gib,
        })
        .collect()
    }

    fn proposed(vram_mib: Option<u32>) -> Option<String> {
        propose_profile(vram_mib, &tiers()).map(|profile| profile.as_str().to_owned())
    }

    #[test]
    fn the_largest_tier_the_memory_reaches_is_proposed_at_its_boundaries() {
        // Below the smallest tier: the smallest, said too small.
        assert_eq!(proposed(Some(3_583)).as_deref(), Some("4gb"));
        assert!(below_smallest_tier(Some(3_583), &tiers()));
        assert_eq!(proposed(Some(4_095)).as_deref(), Some("4gb"));
        assert!(below_smallest_tier(Some(4_095), &tiers()));
        assert_eq!(proposed(Some(4_096)).as_deref(), Some("4gb"));
        assert!(!below_smallest_tier(Some(4_096), &tiers()));
        // A card is counted in whole GiB, rounded: 7 679 MiB is 7 GiB and
        // 7 680 is 8, as 16 303 MiB is the 16 GiB of an RTX 5080.
        assert_eq!(proposed(Some(7_679)).as_deref(), Some("4gb"));
        assert_eq!(proposed(Some(7_680)).as_deref(), Some("8gb"));
        assert_eq!(proposed(Some(11_775)).as_deref(), Some("8gb"));
        assert_eq!(proposed(Some(11_776)).as_deref(), Some("12gb"));
        assert_eq!(proposed(Some(15_871)).as_deref(), Some("12gb"));
        assert_eq!(proposed(Some(15_872)).as_deref(), Some("16gb"));
        assert_eq!(proposed(Some(16_303)).as_deref(), Some("16gb"));
        // 24 GiB is no tier: the largest rung it reaches is 16 GiB.
        assert_eq!(proposed(Some(24_576)).as_deref(), Some("16gb"));
        assert_eq!(proposed(Some(32_255)).as_deref(), Some("16gb"));
        assert_eq!(proposed(Some(32_256)).as_deref(), Some("32gb"));
        assert_eq!(proposed(Some(32_760)).as_deref(), Some("32gb"));
    }

    #[test]
    fn the_cards_the_human_named_get_the_tier_of_their_size() {
        // 6 GB, 8 GB, 10 GB, 12 GB, 16 GB (an RTX 5080 reports 16 303 MiB),
        // 24 GB, 32 GB.
        for (vram_mib, expected) in [
            (6_144, "4gb"),
            (8_192, "8gb"),
            (10_240, "8gb"),
            (12_288, "12gb"),
            (16_303, "16gb"),
            (24_576, "16gb"),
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
    fn no_card_or_unknown_memory_still_proposes_the_smallest_and_accuses_nobody() {
        assert_eq!(proposed(None).as_deref(), Some("4gb"));
        assert!(!below_smallest_tier(None, &tiers()));
        let machine = machine(None, &tiers());
        assert!(machine.card.is_none());
        assert!(!machine.driver_too_old);
        assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("4gb")));
        assert!(!machine.below_smallest_tier);
        // A catalogue with no tier proposes nothing.
        assert_eq!(propose_profile(Some(32_760), &[]), None);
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
        let card = NvidiaCard {
            name: Some("NVIDIA GeForce RTX 5080".to_owned()),
            vram_total_mib: Some(16_303),
            vram_free_mib: Some(14_100),
            driver_version: Some("570.86".to_owned()),
        };

        let machine = machine(Some(card.clone()), &tiers());

        assert_eq!(machine.card, Some(card));
        assert_eq!(machine.driver_minimum, MINIMUM_DRIVER_MAJOR);
        assert!(machine.driver_too_old);
        assert_eq!(machine.proposed_profile, Some(ModelProfileId::new("16gb")));
        assert!(!machine.below_smallest_tier);
    }

    fn model(profile: &str, card_gib: u32) -> CatalogueModel {
        CatalogueModel {
            profile: ModelProfileId::new(profile),
            name: profile.to_owned(),
            download_bytes: 0,
            vram_mib: 0,
            card_gib,
            strength: jarvis_protocol::ModelStrength::Balanced,
            fits: true,
        }
    }

    #[test]
    fn a_model_fits_the_card_its_tier_is_for_and_the_proposed_one_always_does() {
        let card = |mib| {
            machine(
                Some(NvidiaCard {
                    name: Some("NVIDIA GeForce RTX 5080".to_owned()),
                    vram_total_mib: Some(mib),
                    vram_free_mib: None,
                    driver_version: Some("580.65.06".to_owned()),
                }),
                &tiers(),
            )
        };
        let at = |mib| card(mib);

        // A 16 GiB card: 4, 8, 12 and 16 fit, 32 does not.
        assert!(fits(&model("4gb", 4), Some(&at(16_303))));
        assert!(fits(&model("8gb", 8), Some(&at(16_303))));
        assert!(fits(&model("12gb", 12), Some(&at(16_303))));
        assert!(fits(&model("16gb", 16), Some(&at(16_303))));
        assert!(!fits(&model("32gb", 32), Some(&at(16_303))));
        // A 3 GiB card proposes the smallest, which then runs on the
        // processor: it stays choosable, the larger tiers do not.
        assert!(fits(&model("4gb", 4), Some(&at(3_583))));
        assert!(!fits(&model("8gb", 8), Some(&at(3_583))));
        // No card: the proposed smallest alone accuses nobody else.
        let no_card = machine(None, &tiers());
        assert!(fits(&model("4gb", 4), Some(&no_card)));
        assert!(!fits(&model("8gb", 8), Some(&no_card)));
        // The card is not read yet: no model is refused.
        assert!(fits(&model("32gb", 32), None));
    }
}
