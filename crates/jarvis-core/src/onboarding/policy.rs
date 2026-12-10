//! The rules of the first-launch journey that the human decided, and may
//! decide again (JAR-261, [ADR-0072]): every one is a function of this file,
//! so changing a decision is changing one function and its test, never the
//! service around them.
//!
//! [ADR-0072]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0072-onboarding-journey.md

use jarvis_protocol::{OnboardingProgress, OnboardingStep};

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
}
