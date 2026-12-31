//! The ready-made phrases the core says or shows without the model, in the
//! language the user spoke. A leaf: the orchestrator's methods name it, so
//! it imports none of them. The pause's phrase is the one `listen.pause`
//! ends a turn with.

use jarvis_protocol::Lang;

use crate::{messages, quiet_tool};

/// A ready-made phrase of the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Confirmation {
    /// A pause: listening stopped, the conversation is kept.
    Paused,
    /// A command refused because a turn runs, which goes on.
    StillAnswering,
    /// « oui » to a card that takes it on screen only
    /// ([`SpokenAnswer::OnScreenOnly`](super::SpokenAnswer::OnScreenOnly)).
    OnScreen,
    /// A « oui » the card did not take (said too early, or over Jarvis's
    /// voice): the card stays open and the user says it again.
    Unclear,
    /// A spoken request while the model cannot answer it: no turn starts.
    ModelNotReady,
    /// A typed request with more files than one takes: no turn starts.
    TooManyFiles,
    /// A typed request with more images than the model can look at together:
    /// no turn starts.
    TooManyImages,
    /// A spoken request while an update is installed: no turn starts.
    UpdateInstalling,
}

impl Confirmation {
    /// The phrase, in `lang`.
    pub(super) fn text(self, lang: Lang) -> String {
        match self {
            Self::Paused => quiet_tool::paused_text(lang),
            Self::StillAnswering => messages::still_answering(lang),
            Self::OnScreen => messages::confirm_on_screen(lang),
            Self::Unclear => messages::unclear_answer(lang),
            Self::ModelNotReady => messages::model_not_ready(lang),
            Self::TooManyFiles => messages::too_many_files(lang),
            Self::TooManyImages => messages::too_many_images(lang),
            Self::UpdateInstalling => messages::update_installing(lang),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Confirmation, Lang};

    #[test]
    fn every_confirmation_is_written_in_the_users_language() {
        for (confirmation, french, english) in [
            (Confirmation::Paused, "Je me mets en pause.", "Pausing."),
            (
                Confirmation::StillAnswering,
                "Je n'ai pas fini de répondre.",
                "I'm not done answering yet.",
            ),
            (
                Confirmation::OnScreen,
                "Confirme celle-là à l'écran.",
                "Confirm that one on screen.",
            ),
            (
                Confirmation::Unclear,
                "Je n'ai pas compris si je dois le faire.",
                "I didn't understand your answer.",
            ),
            (
                Confirmation::ModelNotReady,
                "Le modèle n'est pas encore prêt.",
                "The model isn't ready yet.",
            ),
            (
                Confirmation::TooManyFiles,
                "Je prends 10 fichiers au plus par demande.",
                "I take 10 files at most per request.",
            ),
            (
                Confirmation::TooManyImages,
                "Je regarde 4 images au plus par demande.",
                "I look at 4 images at most per request.",
            ),
            (
                Confirmation::UpdateInstalling,
                "Jarvis se met à jour : redemande dans un instant.",
                "Jarvis is updating: ask again in a moment.",
            ),
        ] {
            assert_eq!(confirmation.text(Lang::Fr), french, "{confirmation:?}");
            assert_eq!(confirmation.text(Lang::En), english, "{confirmation:?}");
        }
    }
}
