//! What the settings' voice commands say back (JAR-171): why one is
//! refused, in the user's language, the sentence a voice test says, and the
//! id it speaks under. A leaf, so the orchestrator's methods that use it
//! import no command module.

use jarvis_protocol::{CommandError, Lang, TurnId};
use uuid::Uuid;

use super::confirmation::Confirmation;

/// The start of the id a voice test's speech is spoken under. No turn's id
/// has it, so a test's `tts.started` and `tts.ended` are told from an
/// answer's whenever they come, however many tests are queued (JAR-225).
const TEST_SPEECH_PREFIX: &str = "voice-test:";

/// The id one test's speech is spoken under: its own, never a turn's
/// (JAR-114, JAR-171).
pub(super) fn test_speech_id() -> TurnId {
    TurnId::new(format!("{TEST_SPEECH_PREFIX}{}", Uuid::now_v7()))
}

/// Whether `id` is a voice test's speech, not a turn's.
pub(super) fn is_test_speech(id: &TurnId) -> bool {
    id.as_str().starts_with(TEST_SPEECH_PREFIX)
}

/// Why a voice command is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    /// `voice.test` while a turn runs.
    StillAnswering,
    /// The voice cannot say the test: not started, no voice for the
    /// language.
    CannotSpeak,
    /// The voices cannot be read.
    Unreadable,
}

impl Refusal {
    /// The error, its reason in `lang`.
    pub(super) fn error(self, lang: Lang) -> CommandError {
        let reason = self.text(lang).to_owned();
        match self {
            Self::StillAnswering => CommandError::InvalidArgument { reason },
            Self::CannotSpeak | Self::Unreadable => CommandError::VoiceUnavailable { reason },
        }
    }

    /// The reason, for the user.
    fn text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::StillAnswering, lang) => Confirmation::StillAnswering.text(lang),
            (Self::CannotSpeak, Lang::Fr) => "Cette voix ne peut pas parler pour l'instant.",
            (Self::CannotSpeak, Lang::En) => "This voice cannot speak right now.",
            (Self::Unreadable, Lang::Fr) => "Les voix installées ne peuvent pas être lues.",
            (Self::Unreadable, Lang::En) => "The installed voices cannot be read.",
        }
    }
}

/// The sentence a voice test says, in the voice's language.
pub(super) fn sample(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Bonjour, je suis Jarvis. Voici ma voix.",
        Lang::En => "Hello, I'm Jarvis. This is my voice.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_explains_itself_in_the_users_language() {
        for (refusal, french, english) in [
            (
                Refusal::StillAnswering,
                "Je n'ai pas fini de répondre.",
                "I'm not done answering yet.",
            ),
            (
                Refusal::CannotSpeak,
                "Cette voix ne peut pas parler pour l'instant.",
                "This voice cannot speak right now.",
            ),
            (
                Refusal::Unreadable,
                "Les voix installées ne peuvent pas être lues.",
                "The installed voices cannot be read.",
            ),
        ] {
            assert_eq!(refusal.text(Lang::Fr), french, "{refusal:?}");
            assert_eq!(refusal.text(Lang::En), english, "{refusal:?}");
        }
    }

    #[test]
    fn a_refusal_carries_its_text_in_the_right_error() {
        assert!(matches!(
            Refusal::StillAnswering.error(Lang::Fr),
            CommandError::InvalidArgument { reason } if reason == "Je n'ai pas fini de répondre."
        ));
        assert!(matches!(
            Refusal::CannotSpeak.error(Lang::En),
            CommandError::VoiceUnavailable { reason } if reason == "This voice cannot speak right now."
        ));
        assert!(matches!(
            Refusal::Unreadable.error(Lang::Fr),
            CommandError::VoiceUnavailable { reason } if reason.contains("ne peuvent pas être lues")
        ));
    }

    #[test]
    fn the_test_says_one_sentence_in_the_voice_language() {
        assert_eq!(sample(Lang::Fr), "Bonjour, je suis Jarvis. Voici ma voix.");
        assert_eq!(sample(Lang::En), "Hello, I'm Jarvis. This is my voice.");
    }

    #[test]
    fn a_voice_tests_speech_is_told_from_a_turns_by_its_id() {
        let first = test_speech_id();
        let second = test_speech_id();
        assert!(is_test_speech(&first));
        assert!(is_test_speech(&second));
        assert_ne!(first, second, "each test speaks under an id of its own");
        assert!(!is_test_speech(&TurnId::new("turn-1")));
        assert!(!is_test_speech(&TurnId::new(Uuid::now_v7().to_string())));
    }
}
