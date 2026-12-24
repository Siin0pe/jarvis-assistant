//! Where the models go on the first launch: choosing and recording the
//! folder before any download (ADR-0128, ADR-0129).

use jarvis_protocol::{CommandError, CommandOutcome, ModelsFolderProblem, OnboardingStep};

use super::{Onboarding, policy};

impl Onboarding {
    /// `onboarding.models_folder`: checks `choice`, creates and records it as
    /// the models folder before any download (ADR-0129). Answered with the
    /// journey's state when the folder changed, `accepted` when it is the one
    /// already in use.
    ///
    /// # Errors
    ///
    /// [`CommandError::OnboardingRefused`] when the journey is not on its
    /// first folder step, [`CommandError::ModelsFolderRefused`] when the
    /// chosen folder is refused, and [`CommandError::Unavailable`] without a
    /// models folder adapter.
    pub(super) async fn choose_models_folder(
        &self,
        choice: String,
    ) -> Result<CommandOutcome, CommandError> {
        let _turn = self.turn.lock().await;
        let now = self.journey.lock().clone();
        let refuse = |reason: &str| CommandError::OnboardingRefused {
            step: OnboardingStep::Folder,
            reason: reason.to_owned(),
        };
        if !now.open {
            return Err(refuse("the journey is not open"));
        }
        if now.step != OnboardingStep::Folder || now.relaunched {
            return Err(refuse("the models folder is chosen on the folder step"));
        }
        if !policy::folder_may_change(now.open, now.relaunched, now.stored) {
            return Err(refuse(
                "the models folder is chosen before any download starts",
            ));
        }
        let (location, _) =
            self.location
                .get()
                .cloned()
                .ok_or_else(|| CommandError::Unavailable {
                    command: "onboarding.models_folder".to_owned(),
                })?;
        let needed = self.needed_bytes(&now).unwrap_or(0);
        let place = tokio::task::spawn_blocking(move || location.choose(&choice, needed))
            .await
            .map_err(|error| {
                tracing::error!(%error, "the models folder task failed");
                CommandError::ModelsFolderRefused {
                    reason: ModelsFolderProblem::Unavailable,
                }
            })?
            .map_err(|reason| CommandError::ModelsFolderRefused { reason })?;
        let changed = now
            .models_folder
            .as_ref()
            .is_none_or(|previous| previous.folder != place.folder);
        self.journey.lock().models_folder = Some(place);
        self.publish();
        if changed {
            Ok(CommandOutcome::Onboarding {
                onboarding: self.state(),
            })
        } else {
            Ok(CommandOutcome::Accepted)
        }
    }
}
