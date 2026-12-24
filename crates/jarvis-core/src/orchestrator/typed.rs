//! A typed request (`turn.submit`): its text, and the files attached to it.

use jarvis_protocol::{AttachedFiles, CommandError, CommandOutcome, UserInput};

use super::Orchestrator;
use super::confirmation::Confirmation;
use crate::agent::IMAGES_MAX;

/// The most files one request takes, proposed: a turn has 12 steps (§6.2),
/// so a model that reads one file per step still has two left to answer.
const FILES_MAX: usize = 10;

const _: () = assert!(
    FILES_MAX == 10 && IMAGES_MAX == 4,
    "the sentences of `Confirmation` say these numbers"
);

/// The extensions of the images a tool may show. A name says it before any
/// file is opened; an image under another name is still read, and the model
/// is told when an older one no longer fits.
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// Why `files` are too many for one request, if they are.
fn too_many(files: &AttachedFiles) -> Option<Confirmation> {
    let is_image = |name: &str| {
        name.rsplit_once('.').is_some_and(|(_, extension)| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
    };
    if files.paths().len() > FILES_MAX {
        Some(Confirmation::TooManyFiles)
    } else if files.names().filter(|name| is_image(name)).count() > IMAGES_MAX {
        Some(Confirmation::TooManyImages)
    } else {
        None
    }
}

impl Orchestrator {
    /// Starts a turn for `text`, or does without one what
    /// [`typed_answer`](Self::typed_answer) finds in it. A text sent with
    /// files is always a request: « oui » beside a document answers no card.
    pub(super) async fn submit_typed(
        &self,
        text: String,
        attachments: Option<AttachedFiles>,
    ) -> CommandOutcome {
        if let Some(files) = &attachments {
            // Before anything ends the running turn.
            if let Some(refusal) = too_many(files) {
                let lang = self.shared.lock().config.settings.language;
                return CommandOutcome::Rejected {
                    error: CommandError::InvalidArgument {
                        reason: refusal.text(lang).to_owned(),
                    },
                };
            }
        } else if let Some(outcome) = self.typed_answer(&text).await {
            return outcome;
        }
        match self.model_ready() {
            Ok(()) => CommandOutcome::TurnStarted {
                turn_id: self.submit(UserInput::Text { text, attachments }).await,
            },
            Err(error) => CommandOutcome::Rejected { error },
        }
    }
}
