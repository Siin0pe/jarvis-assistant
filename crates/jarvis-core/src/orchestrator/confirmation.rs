//! The ready-made phrases that confirm a direct command, in the
//! language the user spoke. A leaf: the orchestrator's methods name it, so
//! it imports none of them. The pause's phrase is the one `listen.pause`
//! ends a turn with.

use jarvis_protocol::Lang;

use crate::{messages, quiet_tool};

/// A ready-made phrase that confirms a direct command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Confirmation {
    /// « pause »: listening stopped, the conversation is kept.
    Paused,
    /// « tu es là ? »: Jarvis is there.
    Here,
    /// « au revoir »: the conversation ended.
    Goodbye,
    /// « répète » or « plus court » before any answer.
    NothingSaid,
    /// « répète » while a turn runs.
    StillAnswering,
    /// « oui » to a card that takes it on screen only
    /// ([`SpokenAnswer::OnScreenOnly`](super::SpokenAnswer::OnScreenOnly)).
    OnScreen,
    /// A typed « oui » or « non » while a turn runs with no card open:
    /// the turn goes on.
    NoCardOpen,
    /// « annule » to a card that asks to cancel something: yes or no. The
    /// phrase holds neither word, which its echo would answer.
    Unclear,
    /// « nouvelle conversation »: a new session opened.
    NewConversation,
    /// « coupe ta voix »: the answers are only shown.
    VoiceOff,
    /// « reparle »: the answers are spoken again.
    VoiceOn,
    /// « oui, relance-le »: the plugin is starting again.
    Relaunching,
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
            Self::Here => messages::here(lang),
            Self::Goodbye => messages::goodbye(lang),
            Self::NothingSaid => messages::nothing_said(lang),
            Self::StillAnswering => messages::still_answering(lang),
            Self::OnScreen => messages::confirm_on_screen(lang),
            Self::NoCardOpen => messages::no_card_open(lang),
            Self::Unclear => messages::unclear_answer(lang),
            Self::NewConversation => messages::new_conversation(lang),
            Self::VoiceOff => messages::voice_off(lang),
            Self::VoiceOn => messages::voice_on(lang),
            Self::Relaunching => messages::relaunching(lang),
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
            (Confirmation::Here, "Oui, je suis là.", "Yes, I'm here."),
            (Confirmation::Goodbye, "Au revoir.", "Goodbye."),
            (
                Confirmation::NothingSaid,
                "Je n'ai encore rien répondu.",
                "I haven't answered anything yet.",
            ),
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
                Confirmation::NoCardOpen,
                "Je ne t'avais rien demandé.",
                "I hadn't asked you anything.",
            ),
            (
                Confirmation::Unclear,
                "Je n'ai pas compris si je dois le faire.",
                "I didn't understand your answer.",
            ),
            (
                Confirmation::NewConversation,
                "Nouvelle conversation.",
                "New conversation.",
            ),
            (
                Confirmation::VoiceOff,
                "Ma voix est coupée : je réponds par écrit.",
                "My voice is off: I'll answer in writing.",
            ),
            (
                Confirmation::VoiceOn,
                "Ma voix est rallumée.",
                "My voice is back on.",
            ),
            (
                Confirmation::Relaunching,
                "Je le relance.",
                "Restarting it.",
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
