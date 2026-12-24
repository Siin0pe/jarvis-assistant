//! The journey's state in memory.

use jarvis_protocol::{
    MachineState, ModelsFolderPlace, OnboardingProgress, OnboardingStep, WantedModels,
};

/// The journey's state in memory, and what the file says.
#[derive(Debug, Clone)]
pub(super) struct Journey {
    /// What `config.toml` holds under `onboarding`.
    pub(super) stored: Option<OnboardingProgress>,
    pub(super) step: OnboardingStep,
    pub(super) open: bool,
    pub(super) relaunched: bool,
    /// What the core found of the machine; `None` until it read it.
    pub(super) machine: Option<MachineState>,
    /// The models folder in use and its disk's free space; `None` until read.
    pub(super) models_folder: Option<ModelsFolderPlace>,
}

impl Journey {
    /// Whether the models' disk has room for `wanted`; `true` until the
    /// folder is read, so nothing is refused on what is not known.
    pub(super) fn has_room(&self, wanted: &WantedModels) -> bool {
        self.models_folder
            .as_ref()
            .is_none_or(|place| place.has_room(wanted))
    }
}
