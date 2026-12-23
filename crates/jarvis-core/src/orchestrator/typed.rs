//! A typed request (`turn.submit`): its text, and the files attached to it.

use jarvis_protocol::{AttachedFiles, CommandError, CommandOutcome, UserInput};

use super::Orchestrator;
use super::confirmation::Confirmation;

/// The most files one request takes, proposed: a turn has 12 steps (§6.2),
/// so a model that reads one file per step still has two left to answer.
const FILES_MAX: usize = 10;

impl Orchestrator {
    /// Starts a turn for `text`, or does without one what
    /// [`typed_answer`](Self::typed_answer) finds in it. A text sent with
    /// files is always a request: « oui » beside a document answers no card.
    pub(super) async fn submit_typed(
        &self,
        text: String,
        attachments: Option<AttachedFiles>,
    ) -> CommandOutcome {
        match &attachments {
            None => {
                if let Some(outcome) = self.typed_answer(&text).await {
                    return outcome;
                }
            }
            // Before anything ends the running turn.
            Some(files) if files.paths().len() > FILES_MAX => {
                let lang = self.shared.lock().config.settings.language;
                return CommandOutcome::Rejected {
                    error: CommandError::InvalidArgument {
                        reason: Confirmation::TooManyFiles.text(lang).to_owned(),
                    },
                };
            }
            Some(_) => {}
        }
        match self.model_ready() {
            Ok(()) => CommandOutcome::TurnStarted {
                turn_id: self.submit(UserInput::Text { text, attachments }).await,
            },
            Err(error) => CommandOutcome::Rejected { error },
        }
    }
}
