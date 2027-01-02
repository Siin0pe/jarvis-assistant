//! The lone short answers the voice keeps from echoing over Jarvis's voice.
//!
//! The text of a transcript is not compared with what Jarvis said: a phrase
//! heard over him arrives whole. Only a single exact word answer is still
//! told apart: « stop » alone is always the user's; « oui », « non »,
//! « yes » and « no » alone are his echo while his voice plays and the
//! user's once it has stopped.

use jarvis_protocol::TurnId;

use crate::answer::{JarvisVoice, ShortAnswer};

/// What a transcript is, for the listening chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Heard {
    /// The user spoke: it may cut Jarvis and open a turn.
    User,
    /// Jarvis's own lone answer: ignored.
    Echo,
    /// No word in it: ignored, it is neither speech nor echo.
    Nothing,
}

/// Tells a lone short answer during Jarvis's voice from the user's words.
///
/// Give it the turn whose voice was given text ([`said`](Self::said)) and
/// stopped ([`stopped`](Self::stopped)), then ask it about each transcript
/// ([`judge`](Self::judge)).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EchoFilter {
    /// The turn whose voice sounds, if any.
    voice: Option<TurnId>,
}

impl EchoFilter {
    /// A filter that has heard Jarvis say nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Jarvis's voice is given text for `turn_id` (a sentence given to the
    /// voice, or its `tts.started`): a lone « oui » or « non » is his echo
    /// from now on.
    pub fn said(&mut self, turn_id: &TurnId) {
        // A copy: the filter keeps the turn.
        self.voice = Some(turn_id.clone());
    }

    /// The voice of the turn `turn_id` stopped at its `tts.ended`, or the
    /// turn ended without sound: a lone « oui » or « non » is the user's
    /// again. The end of another turn's voice changes nothing.
    pub fn stopped(&mut self, turn_id: &TurnId) {
        if self.voice.as_ref() == Some(turn_id) {
            self.voice = None;
        }
    }

    /// What the transcript `text` is: a lone short answer while Jarvis
    /// speaks is his echo except « stop »; any text of more than one word
    /// is the user's.
    #[must_use]
    pub fn judge(&self, text: &str) -> Heard {
        if !text.chars().any(char::is_alphanumeric) {
            return Heard::Nothing;
        }
        if let Some(answer) = ShortAnswer::of_text(text) {
            let voice = if self.voice.is_some() {
                JarvisVoice::Speaking
            } else {
                JarvisVoice::Finished
            };
            if !answer.counts(voice) {
                return Heard::Echo;
            }
        }
        Heard::User
    }
}
