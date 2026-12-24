//! Which models a first launch may download on the disk it has (ADR-0129):
//! one list, from the model the card proposes to the lightest, gives the
//! model proposed, the ones refused and what blocks a step.

use jarvis_protocol::{CommandError, ModelProfileId, ModelsFolderProblem, WantedModels};

use super::journey::Journey;
use super::{Onboarding, policy};

impl Onboarding {
    /// The models downloaded with `profile`: the recognition model
    /// recommended for the processor comes with it. A relaunch adds none: the
    /// one in the settings is installed.
    pub(super) fn with_recognition(
        journey: &Journey,
        profile: Option<ModelProfileId>,
    ) -> WantedModels {
        WantedModels {
            profile,
            recognition: journey
                .machine
                .as_ref()
                .filter(|_| !journey.relaunched)
                .map(|machine| machine.recommended_recognition)
                .unwrap_or_default(),
        }
    }

    /// What the first launch may download, the best first: the active
    /// profile alone once it is chosen, else the one the card proposes and
    /// the lighter ones. Never empty.
    pub(super) fn acceptable_models(&self, journey: &Journey) -> Vec<WantedModels> {
        match self.chosen_profile() {
            Some(profile) => vec![Self::with_recognition(journey, Some(profile))],
            None => self.proposals(journey),
        }
    }

    /// The best of [`Self::acceptable_models`] the disk has room for.
    pub(super) fn wanted_models(&self, journey: &Journey) -> WantedModels {
        best(journey, self.acceptable_models(journey))
    }

    /// The model proposed: the card's own, or the best lighter one when the
    /// disk has no room for it.
    pub(super) fn proposed_models(&self, journey: &Journey) -> WantedModels {
        best(journey, self.proposals(journey))
    }

    /// Refuses the downloads a disk has no room for, before the first one.
    /// The folder is read again, so the user may free some space and retry.
    ///
    /// # Errors
    ///
    /// [`CommandError::ModelsFolderRefused`] when the disk is too small.
    pub(super) async fn check_room(&self) -> Result<(), CommandError> {
        self.refresh_models_folder().await;
        let journey = self.journey.lock().clone();
        if journey.has_room(&self.wanted_models(&journey)) {
            return Ok(());
        }
        Err(CommandError::ModelsFolderRefused {
            reason: ModelsFolderProblem::DiskFull,
        })
    }

    fn proposals(&self, journey: &Journey) -> Vec<WantedModels> {
        let proposed = journey
            .machine
            .as_ref()
            .and_then(|machine| machine.proposed_profile.as_ref());
        let Some(proposed) = proposed else {
            return vec![Self::with_recognition(journey, None)];
        };
        policy::proposals(proposed, &self.tiers)
            .into_iter()
            .map(|profile| Self::with_recognition(journey, Some(profile)))
            .collect()
    }

    fn chosen_profile(&self) -> Option<ModelProfileId> {
        self.host
            .get()
            .filter(|host| host.profile_chosen())
            .and_then(|host| host.active_profile())
    }
}

/// The first of `models` the disk has room for, or the lightest, the last,
/// when it has room for none.
fn best(journey: &Journey, mut models: Vec<WantedModels>) -> WantedModels {
    match models.iter().position(|wanted| journey.has_room(wanted)) {
        Some(index) => models.swap_remove(index),
        None => models.pop().unwrap_or_default(),
    }
}
