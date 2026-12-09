//! The ready-made phrases that confirm a direct command (JAR-114), in the
//! language the user spoke. A leaf: the orchestrator's methods name it, so
//! it imports none of them.

use jarvis_protocol::Lang;

/// A ready-made phrase that confirms a direct command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Confirmation {
    /// « pause »: listening stopped, the conversation is kept.
    Paused,
    /// « au revoir »: the conversation ended.
    Goodbye,
    /// « répète » or « plus court » before any answer.
    NothingSaid,
    /// « répète » while a turn runs.
    StillAnswering,
    /// « oui » to a card that names untrusted sources (ADR-0030).
    OnScreen,
    /// A typed « oui » or « non » while a turn runs with no card open
    /// (JAR-141): the turn goes on.
    NoCardOpen,
    /// « nouvelle conversation »: a new session opened (JAR-191).
    NewConversation,
    /// « coupe ta voix »: the answers are only shown.
    VoiceOff,
    /// « reparle »: the answers are spoken again.
    VoiceOn,
    /// « oui, relance-le »: the plugin is starting again (JAR-176).
    Relaunching,
}

impl Confirmation {
    /// The phrase, in `lang`.
    pub(super) fn text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Paused, Lang::Fr) => "Je me mets en pause.",
            (Self::Paused, Lang::En) => "Pausing.",
            (Self::Goodbye, Lang::Fr) => "Au revoir.",
            (Self::Goodbye, Lang::En) => "Goodbye.",
            (Self::NothingSaid, Lang::Fr) => "Je n'ai encore rien répondu.",
            (Self::NothingSaid, Lang::En) => "I haven't answered anything yet.",
            (Self::StillAnswering, Lang::Fr) => "Je n'ai pas fini de répondre.",
            (Self::StillAnswering, Lang::En) => "I'm not done answering yet.",
            (Self::OnScreen, Lang::Fr) => {
                "Cette étape suit un contenu venu de l'extérieur : confirme-la à l'écran."
            }
            (Self::OnScreen, Lang::En) => {
                "This step follows content from outside: please confirm it on screen."
            }
            (Self::NoCardOpen, Lang::Fr) => "Aucune question n'attend de réponse : je continue.",
            (Self::NoCardOpen, Lang::En) => {
                "No question is waiting for an answer: I'm carrying on."
            }
            (Self::NewConversation, Lang::Fr) => "Nouvelle conversation.",
            (Self::NewConversation, Lang::En) => "New conversation.",
            (Self::VoiceOff, Lang::Fr) => "Ma voix est coupée : je réponds par écrit.",
            (Self::VoiceOff, Lang::En) => "My voice is off: I'll answer in writing.",
            (Self::VoiceOn, Lang::Fr) => "Ma voix est rallumée.",
            (Self::VoiceOn, Lang::En) => "My voice is back on.",
            (Self::Relaunching, Lang::Fr) => "Je le relance.",
            (Self::Relaunching, Lang::En) => "Restarting it.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_confirmation_is_written_in_the_users_language() {
        for (confirmation, french, english) in [
            (Confirmation::Paused, "Je me mets en pause.", "Pausing."),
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
                "Cette étape suit un contenu venu de l'extérieur : confirme-la à l'écran.",
                "This step follows content from outside: please confirm it on screen.",
            ),
            (
                Confirmation::NoCardOpen,
                "Aucune question n'attend de réponse : je continue.",
                "No question is waiting for an answer: I'm carrying on.",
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
        ] {
            assert_eq!(confirmation.text(Lang::Fr), french, "{confirmation:?}");
            assert_eq!(confirmation.text(Lang::En), english, "{confirmation:?}");
        }
    }
}
