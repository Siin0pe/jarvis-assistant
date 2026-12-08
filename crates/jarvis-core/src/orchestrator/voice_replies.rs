//! What the settings' voice commands say back (JAR-171): why one is
//! refused, in the user's language, and the sentence a voice test says.
//! A leaf, so the orchestrator's methods that use it import no command
//! module.

use jarvis_protocol::{CommandError, Lang};

use super::confirmation::Confirmation;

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
