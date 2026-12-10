//! The first-launch journey (JAR-255, [ADR-0072]): its seven steps, the
//! state the core publishes, and the progress `config.toml` keeps.
//!
//! [ADR-0072]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0072-onboarding-journey.md

use std::fmt;

use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::ModelProfileId;
use crate::model::CatalogueModel;

/// A step of the journey. The order is the core's: the HUD draws its rail
/// from [`OnboardingState::steps`], never from a list of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OnboardingStep {
    /// What Jarvis does, what stays on the computer.
    Welcome,
    /// The graphics card, its memory, the driver.
    Machine,
    /// The language model, by profile.
    Model,
    /// The language, the voice of that language, a test listen.
    Voice,
    /// The microphone, its level, one « Jarvis » said.
    Microphone,
    /// The progress of `models.state`.
    Download,
    /// The shortcuts, an example sentence, the end.
    Ready,
}

impl OnboardingStep {
    /// Every step, in the journey's order.
    pub const ALL: [Self; 7] = [
        Self::Welcome,
        Self::Machine,
        Self::Model,
        Self::Voice,
        Self::Microphone,
        Self::Download,
        Self::Ready,
    ];

    /// The step's id, as it is written on the wire and in `config.toml`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Welcome => "welcome",
            Self::Machine => "machine",
            Self::Model => "model",
            Self::Voice => "voice",
            Self::Microphone => "microphone",
            Self::Download => "download",
            Self::Ready => "ready",
        }
    }

    /// The step at `id`, or `None` when no step has that id.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|step| step.id() == id)
    }

    /// The position of the step in the journey, from 0.
    ///
    /// A `match` rather than a search of [`Self::ALL`]: a step added to the
    /// enum is then a compile error here until it has its place, instead of
    /// silently taking index 0.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Machine => 1,
            Self::Model => 2,
            Self::Voice => 3,
            Self::Microphone => 4,
            Self::Download => 5,
            Self::Ready => 6,
        }
    }

    /// The step after this one, `None` after the last.
    #[must_use]
    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }
}

impl fmt::Display for OnboardingStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// The smallest NVIDIA driver major version the shipped CUDA build of
/// llama-server runs on (JAR-262): CUDA 13.x needs the R580 branch or later
/// ([ADR-0070]).
///
/// [ADR-0070]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0070-llama-server-cuda-sidecar.md
pub const MINIMUM_DRIVER_MAJOR: u32 = 580;

/// The NVIDIA card the shipped CUDA build runs on (JAR-262), as its driver
/// reports it.
///
/// Each value the driver did not give is `None`, never a made-up zero. The
/// name and version are shown to the user; the memory is what the tier is
/// proposed from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NvidiaCard {
    /// The card's name, as its driver reports it, for example
    /// `NVIDIA GeForce RTX 5080`.
    pub name: Option<String>,
    /// Total video memory, in MiB.
    pub vram_total_mib: Option<u32>,
    /// Free video memory, in MiB.
    pub vram_free_mib: Option<u32>,
    /// The driver's version, as it reports it, for example `580.65.06`.
    pub driver_version: Option<String>,
}

/// What the core found of the machine, for the journey's « The machine »
/// step (JAR-262). The core decides it; the HUD only draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MachineState {
    /// The NVIDIA card, `None` on a machine without one.
    pub card: Option<NvidiaCard>,
    /// The driver major version the CUDA build needs
    /// ([`MINIMUM_DRIVER_MAJOR`]).
    pub driver_minimum: u32,
    /// The driver is older than [`Self::driver_minimum`].
    pub driver_too_old: bool,
    /// The catalogue tier the card's memory proposes: the largest whose
    /// card size it reaches, the smallest of the catalogue when none does or
    /// when there is no card. `None` when the catalogue has no tier.
    pub proposed_profile: Option<ModelProfileId>,
    /// The card's video memory is below the smallest tier of the catalogue,
    /// so the smallest runs partly on the processor.
    pub below_smallest_tier: bool,
}

/// Where the journey stands, as `onboarding.state` publishes it and
/// `onboarding.get` answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct OnboardingState {
    /// The steps of the journey, in order.
    pub steps: Vec<OnboardingStep>,
    /// The step the user is on; the last one reached when the journey is
    /// closed.
    pub step: OnboardingStep,
    /// The journey is open: the only thing the HUD obeys.
    pub open: bool,
    /// Opened again from the settings (`onboarding.restart`): held in
    /// memory, never written.
    pub relaunched: bool,
    /// What the core found of the machine (JAR-262); `None` until it has
    /// read it, which the start does before the model.
    pub machine: Option<MachineState>,
    /// The language models the journey offers, from the catalogue
    /// (JAR-265), with what the core judged of the card it found.
    pub models: Vec<CatalogueModel>,
    /// The active profile is written in `config.toml`: a choice of the
    /// user's, never the default the first start seeded (JAR-265,
    /// ADR-0072 point 2). The model step preselects the proposed profile
    /// until this is true, and the recorded one after.
    pub profile_chosen: bool,
}

/// What `config.toml` keeps of the journey, under the one key `onboarding`:
/// a step id, or `"done"`. A missing key means the journey was never
/// started. A value that is neither is an error, never a default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OnboardingProgress {
    /// The last step the user reached.
    Step(OnboardingStep),
    /// The journey ended.
    Done,
}

impl OnboardingProgress {
    /// The value written under `onboarding`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Step(step) => step.id(),
            Self::Done => "done",
        }
    }
}

impl Serialize for OnboardingProgress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for OnboardingProgress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        if id == "done" {
            return Ok(Self::Done);
        }
        OnboardingStep::from_id(&id).map(Self::Step).ok_or_else(|| {
            de::Error::custom(format!(
                "`onboarding` is {id:?}: a step id (welcome, machine, model, voice, \
                 microphone, download, ready) or \"done\" was expected"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_in_the_order_of_the_journey_and_each_knows_the_next() {
        let ids: Vec<_> = OnboardingStep::ALL.iter().map(|step| step.id()).collect();
        assert_eq!(
            ids,
            [
                "welcome",
                "machine",
                "model",
                "voice",
                "microphone",
                "download",
                "ready"
            ]
        );
        assert_eq!(
            OnboardingStep::Welcome.next(),
            Some(OnboardingStep::Machine)
        );
        assert_eq!(OnboardingStep::Ready.next(), None);
        for step in OnboardingStep::ALL {
            assert_eq!(OnboardingStep::from_id(step.id()), Some(step));
            assert_eq!(
                serde_json::to_value(step).unwrap(),
                serde_json::json!(step.id())
            );
        }
    }

    #[test]
    fn every_step_knows_its_index_in_the_journey() {
        for (index, step) in OnboardingStep::ALL.into_iter().enumerate() {
            assert_eq!(step.index(), index, "{step}");
            assert_eq!(OnboardingStep::ALL.get(index), Some(&step), "{step}");
            assert_eq!(
                step.next(),
                OnboardingStep::ALL.get(index + 1).copied(),
                "{step}"
            );
        }
    }

    #[test]
    fn the_progress_is_a_step_id_or_done_and_nothing_else() {
        let read = |text: &str| serde_json::from_str::<OnboardingProgress>(text);
        assert_eq!(
            read("\"microphone\"").unwrap(),
            OnboardingProgress::Step(OnboardingStep::Microphone)
        );
        assert_eq!(read("\"done\"").unwrap(), OnboardingProgress::Done);
        for bad in ["\"Done\"", "\"\"", "\"end\"", "3", "true"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        let message = read("\"end\"").unwrap_err().to_string();
        assert!(message.contains("`onboarding`"), "{message}");
        assert_eq!(
            serde_json::to_string(&OnboardingProgress::Done).unwrap(),
            "\"done\""
        );
    }
}
