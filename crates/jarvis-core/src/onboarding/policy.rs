//! The rules of the first-launch journey ([ADR-0072]): every one
//! is a function of this file, so changing a rule is changing one function
//! and its test, never the service around them.
//!
//! [ADR-0072]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0072-onboarding-journey.md

use jarvis_protocol::{
    Bytes, CATALOGUE_CONTEXT, CatalogueModel, CatalogueTier, ContextSize, Gib, GraphicsCard,
    Hardware, LARGE_CONTEXT, MINIMUM_DRIVER_MAJOR, MachineState, Mib, ModelProfileId,
    OnboardingProgress, OnboardingStep, Processor, RecognitionModel,
};

/// What the core knows of the machine when it judges a step.
#[derive(Debug, Clone, Copy)]
pub struct Facts {
    /// The active profile is written in `config.toml`.
    pub profile_chosen: bool,
    /// Every model of `models.state` is ready.
    pub models_ready: bool,
}

/// Where the journey stands when Jarvis starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JourneyStart {
    /// The step it opens on.
    pub step: OnboardingStep,
    /// Whether it opens at all.
    pub open: bool,
}

/// **No migration.** What `config.toml`
/// says when Jarvis starts: the step the journey opens on, and whether it
/// opens. A missing key is a journey never started, whatever else the file
/// holds (an install of an earlier version included): it opens once. A step
/// reopens on that step; `"done"` stays closed.
#[must_use]
pub fn initial(stored: Option<OnboardingProgress>) -> JourneyStart {
    let (step, open) = match stored {
        None => (OnboardingStep::Folder, true),
        Some(OnboardingProgress::Step(step)) => (step, true),
        Some(OnboardingProgress::Done) => (OnboardingStep::Ready, false),
    };
    JourneyStart { step, open }
}

/// **The microphone step may be passed** (« Passer »). The wake on the name
/// then stays on and the microphone on the system's.
pub const MICROPHONE_MAY_BE_PASSED: bool = true;

/// **The language model downloads in the background from the voice step.**
/// The first step after which the language model and its vision projector are
/// wanted: the user has chosen the folder first, then the model, and the
/// download then runs while they do the next steps.
pub const LANGUAGE_MODEL_FROM: OnboardingStep = OnboardingStep::Voice;

/// Whether the listening and voice models may download, given what
/// `config.toml` says: once the folder step has been left, or when the
/// journey is over. A journey not started, or still on its folder step,
/// downloads nothing at all.
#[must_use]
pub fn downloads_allowed(stored: Option<OnboardingProgress>) -> bool {
    match stored {
        None => false,
        Some(OnboardingProgress::Done) => true,
        Some(OnboardingProgress::Step(step)) => step.index() > OnboardingStep::Folder.index(),
    }
}

/// Whether the models folder may still be chosen, given what `config.toml`
/// says: only on the journey's first run, before anything is downloaded.
#[must_use]
pub fn folder_may_change(open: bool, relaunched: bool, stored: Option<OnboardingProgress>) -> bool {
    open && !relaunched && !downloads_allowed(stored)
}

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
        // Welcome and the machine inform; no result blocks the journey. The
        // room on the models' disk is checked apart (`check_room`), as it
        // reads the disk. The voice step accepts what is preselected.
        OnboardingStep::Folder
        | OnboardingStep::Welcome
        | OnboardingStep::Machine
        | OnboardingStep::Voice => Ok(()),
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
/// ([ADR-0070]). Only the major version counts (`580.65.06` is the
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

/// The tier the catalogue proposes for a card of `vram_mib` of video memory:
/// the largest whose card size the memory reaches, so the room the catalogue
/// left for the desktop stays; of two tiers for one card size, the first of
/// the catalogue (ADR-0087). The smallest tier when none
/// fits or when the memory is unknown (no card, or a driver that did not
/// give it), so the journey goes on; [`below_smallest_tier`] says the card
/// is too small.
#[must_use]
pub fn propose_profile(vram_mib: Option<Mib>, tiers: &[CatalogueTier]) -> Option<ModelProfileId> {
    let smallest = smallest_tier(tiers)?;
    let fits = vram_mib.and_then(|total| {
        let gib = total.whole_gib();
        // Reversed: `max_by_key` keeps the last of equal sizes, and the first
        // of the catalogue is the one proposed.
        tiers
            .iter()
            .rev()
            .filter(|tier| tier.size_gib <= gib)
            .max_by_key(|tier| tier.size_gib)
    });
    Some(fits.unwrap_or(smallest).profile.clone())
}

/// What may be downloaded for a card the catalogue proposes `proposed` for,
/// the best first: `proposed`, then the tiers for cards no larger, down to
/// the smallest. A disk without room for the first may hold a later one.
#[must_use]
pub fn proposals(proposed: &ModelProfileId, tiers: &[CatalogueTier]) -> Vec<ModelProfileId> {
    let size = tiers
        .iter()
        .find(|tier| &tier.profile == proposed)
        .map(|tier| tier.size_gib);
    let mut lighter: Vec<_> = tiers
        .iter()
        .filter(|tier| &tier.profile != proposed && Some(tier.size_gib) <= size)
        .collect();
    // Stable: of two tiers for one card size, the first of the catalogue.
    lighter.sort_by_key(|tier| std::cmp::Reverse(tier.size_gib));
    std::iter::once(proposed.clone())
        .chain(lighter.into_iter().map(|tier| tier.profile.clone()))
        .collect()
}

/// The card's video memory is below the smallest tier of the catalogue:
/// the smallest model then runs partly on the processor.
#[must_use]
pub fn below_smallest_tier(vram_mib: Option<Mib>, tiers: &[CatalogueTier]) -> bool {
    match (vram_mib, smallest_tier(tiers)) {
        (Some(total), Some(smallest)) => total < smallest.size_gib.mib(),
        _ => false,
    }
}

/// The video memory llama-server's `--fit` leaves free on the card, in MiB
/// (its default `--fit-target`, ADR-0088).
pub const FIT_FREE_MIB: Mib = Mib::new(1_024);

/// The largest GGUF file the user may bring for a card of `vram_mib` of
/// video memory: the card's memory less what `--fit` leaves free, so the
/// model's weights all sit on the card. `None` when the memory is unknown
/// (no card, or a driver that did not give it): no size is then refused.
#[must_use]
pub fn brought_model_max_mib(vram_mib: Option<Mib>) -> Option<Mib> {
    vram_mib.map(|total| total.saturating_sub(FIT_FREE_MIB))
}

/// The context, in tokens, a model of the catalogue is launched with for
/// `choice`. A size chosen by hand is kept whatever the card: what does not
/// fit goes to RAM. Automatic takes 128k when the model (`model_mib` at 32k),
/// the KV cache the 96k more tokens take and [`FIT_FREE_MIB`] fit the card's
/// `vram_mib`, else 32k, as for an unknown card.
#[must_use]
pub fn context_size(
    choice: ContextSize,
    model_mib: Mib,
    bytes_per_token: Bytes,
    vram_mib: Option<Mib>,
) -> u32 {
    if let Some(tokens) = choice.tokens() {
        return tokens;
    }
    let extra = u64::from(LARGE_CONTEXT - CATALOGUE_CONTEXT);
    let extra_mib = Bytes::new(extra.saturating_mul(bytes_per_token.get())).mib_rounded_up();
    let needed = u64::from(model_mib.get())
        .saturating_add(u64::from(extra_mib.get()))
        .saturating_add(u64::from(FIT_FREE_MIB.get()));
    match vram_mib {
        Some(card) if needed <= u64::from(card.get()) => LARGE_CONTEXT,
        _ => CATALOGUE_CONTEXT,
    }
}

/// Minimum graphics card memory, in GiB, for a model larger than the card to
/// offload excess weights to system RAM while keeping GPU compute and the
/// vision projector on the card (ADR-0117, proposed).
pub const MIN_HYBRID_GPU_GIB: Gib = Gib::new(8);

/// System RAM kept free for the OS, voice chain and desktop when judging
/// whether excess model weights fit in RAM, in MiB (8 GiB; ADR-0117, proposed).
pub const RAM_OS_RESERVE_MIB: Mib = Mib::new(8 * 1_024);

/// The model fits the machine the core found: the catalogue's tier
/// for it is no larger than the card's memory, it is the profile the
/// core proposes, or the card holds the GPU floor ([`MIN_HYBRID_GPU_GIB`])
/// and card memory plus system RAM beyond [`RAM_OS_RESERVE_MIB`] reach the
/// model's estimated footprint so llama-server can offload excess weights to
/// RAM automatically (ADR-0117). The proposed one always fits: on a card
/// below the smallest tier, or on no card at all, it runs partly on the
/// processor (the machine step says so). `true` before the card was read, so
/// a step shown before detection accuses no model.
#[must_use]
pub fn fits(model: &CatalogueModel, machine: Option<&MachineState>) -> bool {
    let Some(machine) = machine else {
        return true;
    };
    if machine.proposed_profile.as_ref() == Some(&model.profile) {
        return true;
    }
    let Some(vram) = machine.card.as_ref().and_then(|card| card.vram_total_mib) else {
        return false;
    };
    if model.card_gib <= vram.whole_gib() {
        return true;
    }
    let Some(ram) = machine.memory_total_mib else {
        return false;
    };
    vram.whole_gib() >= MIN_HYBRID_GPU_GIB
        && model.vram_mib.get() > 0
        && vram
            .get()
            .saturating_add(ram.saturating_sub(RAM_OS_RESERVE_MIB).get())
            >= model.vram_mib.get()
}

/// The recognition model recommended for `processor` (ADR-0114): the
/// medium one, whose second pass reads each request again, on a processor
/// that runs AVX2; the light one otherwise, and when the processor was not
/// read. The i5-3470 reference machine has no AVX2, and the medium model's
/// delay on it is not measured.
#[must_use]
pub fn recommended_recognition(processor: Option<&Processor>) -> RecognitionModel {
    if processor.and_then(|processor| processor.avx2) == Some(true) {
        RecognitionModel::Medium
    } else {
        RecognitionModel::Light
    }
}

/// What the core found of the machine: the card, whether its
/// driver is old enough to run the CUDA build, the catalogue's proposal,
/// and the processor and memory as the system gave them.
#[must_use]
pub fn machine(
    card: Option<GraphicsCard>,
    hardware: Hardware,
    tiers: &[CatalogueTier],
) -> MachineState {
    let vram_mib = card.as_ref().and_then(|card| card.vram_total_mib);
    MachineState {
        memory_total_mib: hardware.memory_total_mib,
        driver_minimum: MINIMUM_DRIVER_MAJOR,
        driver_too_old: card
            .as_ref()
            .and_then(|card| card.driver_version.as_deref())
            .is_some_and(driver_too_old),
        proposed_profile: propose_profile(vram_mib, tiers),
        below_smallest_tier: below_smallest_tier(vram_mib, tiers),
        brought_model_max_mib: brought_model_max_mib(vram_mib),
        recommended_recognition: recommended_recognition(hardware.processor.as_ref()),
        processor: hardware.processor,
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
mod tests;
