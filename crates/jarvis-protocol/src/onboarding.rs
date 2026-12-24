//! The first-launch journey ([ADR-0072], [ADR-0129]): its eight steps, the
//! state the core publishes, and the progress `config.toml` keeps.
//!
//! [ADR-0072]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0072-onboarding-journey.md
//! [ADR-0129]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0129-first-launch-models-folder.md

use std::fmt;

use jarvis_protocol_derive::WireName;
use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::ModelProfileId;
use crate::model::CatalogueModel;
use crate::models_folder::ModelsFolderReport;

/// A step of the journey. The order is the core's: the HUD draws its rail
/// from [`OnboardingState::steps`], never from a list of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName)]
#[serde(rename_all = "camelCase")]
// `id()`, as written on the wire and in `config.toml`, and `from_id()`, read
// from the serde attributes.
#[wire_name(get = "id", from = "from_id")]
#[ts(export)]
pub enum OnboardingStep {
    /// Where the heavy models go, before any download.
    Folder,
    /// What Jarvis does, what stays on the computer.
    Welcome,
    /// The graphics card, the processor, the memory.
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
    pub const ALL: [Self; 8] = [
        Self::Folder,
        Self::Welcome,
        Self::Machine,
        Self::Model,
        Self::Voice,
        Self::Microphone,
        Self::Download,
        Self::Ready,
    ];

    /// The position of the step in the journey, from 0.
    ///
    /// A `match` rather than a search of [`Self::ALL`]: a step added to the
    /// enum is then a compile error here until it has its place, instead of
    /// silently taking index 0.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Folder => 0,
            Self::Welcome => 1,
            Self::Machine => 2,
            Self::Model => 3,
            Self::Voice => 4,
            Self::Microphone => 5,
            Self::Download => 6,
            Self::Ready => 7,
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
/// llama-server runs on: CUDA 13.x needs the R580 branch or later
/// ([ADR-0070]).
///
/// [ADR-0070]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0070-llama-server-cuda-sidecar.md
pub const MINIMUM_DRIVER_MAJOR: u32 = 580;

/// The NVIDIA card the shipped CUDA build runs on, as its driver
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
    pub vram_total_mib: Option<crate::Mib>,
    /// Free video memory, in MiB.
    pub vram_free_mib: Option<crate::Mib>,
    /// The driver's version, as it reports it, for example `580.65.06`.
    pub driver_version: Option<String>,
}

/// The processor, as the system reports it.
///
/// Each value the system did not give is `None`, never a made-up zero, and
/// the HUD shows none of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Processor {
    /// The processor's name, as the system reports it, for example
    /// `AMD Ryzen 9 9950X 16-Core Processor`.
    pub name: Option<String>,
    /// Physical cores, every processor of the machine together.
    pub cores: Option<u32>,
    /// Threads the system runs at once: the logical processors.
    pub threads: Option<u32>,
    /// Whether it runs AVX2 instructions; `None` when it was not read. The
    /// recognition model the journey recommends follows it (ADR-0114).
    pub avx2: Option<bool>,
}

/// What the core found of the machine, for the journey's « The machine »
/// step. The core decides it; the HUD only draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MachineState {
    /// The NVIDIA card, `None` on a machine without one.
    pub card: Option<NvidiaCard>,
    /// The processor, `None` when the system gave nothing of it.
    pub processor: Option<Processor>,
    /// The machine's memory, in MiB; `None` when the system did not give it.
    pub memory_total_mib: Option<crate::Mib>,
    /// The driver major version the CUDA build needs
    /// ([`MINIMUM_DRIVER_MAJOR`]).
    pub driver_minimum: u32,
    /// The driver is older than [`Self::driver_minimum`].
    pub driver_too_old: bool,
    /// The catalogue tier the card's memory proposes: the largest whose
    /// card size it reaches, the smallest of the catalogue when none does or
    /// when there is no card. In the journey's state, a lighter tier when the
    /// models' disk has no room for that one. `None` when the catalogue has
    /// no tier.
    pub proposed_profile: Option<ModelProfileId>,
    /// The card's video memory is below the smallest tier of the catalogue,
    /// so the smallest runs partly on the processor.
    pub below_smallest_tier: bool,
    /// The largest GGUF file the user may bring for this card, in MiB: its
    /// video memory less what the model server leaves free. `None` when the
    /// card's memory is unknown, and then no size is refused.
    pub brought_model_max_mib: Option<crate::Mib>,
    /// The recognition model the journey recommends for the processor,
    /// preselected on a first launch (ADR-0114).
    pub recommended_recognition: crate::RecognitionModel,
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
    /// What the core found of the machine; `None` until it has
    /// read it, which the start does before the model.
    pub machine: Option<MachineState>,
    /// The language models the journey offers, from the catalogue,
    /// with what the core judged of the card it found.
    pub models: Vec<CatalogueModel>,
    /// The active profile is written in `config.toml`: a choice of the
    /// user's, never the default the first start seeded
    /// (ADR-0072 point 2). The model step preselects the proposed profile
    /// until this is true, and the recorded one after.
    pub profile_chosen: bool,
    /// Where the models go on a first launch, the free space of its disk and
    /// the space the proposed profile needs; `None` until the core read it.
    pub models_folder: Option<ModelsFolderReport>,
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
                "`onboarding` is {id:?}: a step id (folder, welcome, machine, \
                 model, voice, microphone, download, ready) or \"done\" was expected"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_in_the_order_of_the_journey_and_each_knows_the_next() {
        let ids: Vec<_> = OnboardingStep::ALL.iter().map(OnboardingStep::id).collect();
        assert_eq!(
            ids,
            [
                "folder",
                "welcome",
                "machine",
                "model",
                "voice",
                "microphone",
                "download",
                "ready"
            ]
        );
        assert_eq!(OnboardingStep::Folder.next(), Some(OnboardingStep::Welcome));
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
