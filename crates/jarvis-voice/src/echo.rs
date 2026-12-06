//! Jarvis's own voice heard back in the microphone, recognized on the text
//! (JAR-104).
//!
//! Echo cancellation (JAR-103) removes most of the voice from the audio;
//! what is left can still be transcribed. The [`EchoFilter`] compares a
//! transcript with what Jarvis says or has just said: when most of its
//! words come from there, it is Jarvis's echo, ignored, so it neither cuts
//! the voice nor opens a turn. The original Kobi filtered its echo the same
//! way (`kobi-app/src/voix.rs`, `est_echo`, KOB-374).
//!
//! The rules, decided on 5 December 2026 with JAR-98:
//!
//! - « stop » said alone is never echo;
//! - « oui », « non », « yes » or « no » said alone is never echo once
//!   Jarvis has finished speaking; while he speaks, only « stop » counts, so
//!   such a word is taken for echo;
//! - a short phrase ([`SHORT_PHRASE_WORDS`] words or fewer) is echo only when
//!   all its words come from what Jarvis said, so it cuts him as soon as one
//!   word does not;
//! - a longer phrase is echo when its share of words found in what Jarvis
//!   said reaches [`EchoSettings::echo_share`].
//!
//! Jarvis's echo can arrive while he speaks and for [`EchoSettings::tail`]
//! after (the recognizer's delay and the room's reverberation); past it,
//! every transcript is the user's.

mod words;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Words a phrase has at most to be short: echo only when all its words
/// come from what Jarvis said (JAR-104, proposed from the corpus of
/// `tests/echo.rs`).
pub const SHORT_PHRASE_WORDS: usize = 2;

/// The word that always counts, said alone.
const STOP: &str = "stop";

/// Answers that count alone once Jarvis has finished speaking: French and
/// English, after [`words`](words::words) folded them.
const ANSWERS: [&str; 4] = ["oui", "non", "yes", "no"];

/// The settings of an [`EchoFilter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EchoSettings {
    /// Share of a phrase's words, in `(0, 1]`, found in what Jarvis said
    /// from which a phrase longer than [`SHORT_PHRASE_WORDS`] is echo.
    pub echo_share: f32,
    /// How long after Jarvis stopped speaking his echo can still arrive.
    pub tail: Duration,
    /// Characters of Jarvis's latest words kept to compare with, at most:
    /// a turn's text plus the previous one's while its echo can arrive.
    pub kept_chars: usize,
}

impl Default for EchoSettings {
    /// The proposed values (JAR-104): a share of 0.7, the middle of the
    /// range that classifies the corpus of `tests/echo.rs` (0.65 to 0.8;
    /// Kobi's 0.6 took « et demain il fera beau », said over « il fait beau
    /// », for echo); a tail of 6 s and 600 characters kept, Kobi's values on
    /// the same reference machine (`ECHO_APRES`, `ECHO_GARDE`).
    fn default() -> Self {
        Self {
            echo_share: 0.7,
            tail: Duration::from_secs(6),
            kept_chars: 600,
        }
    }
}

/// Settings an [`EchoFilter`] refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum EchoError {
    /// [`EchoSettings::echo_share`] is not in `(0, 1]`.
    #[error("the echo share must be above 0 and at most 1")]
    ShareOutOfRange,
}

/// What a transcript is, for the listening chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Heard {
    /// The user spoke: the transcript may cut Jarvis and open a turn.
    User,
    /// Jarvis's own voice: ignored.
    Echo,
    /// No word in it: ignored, it is neither speech nor echo.
    Nothing,
}

/// Whether Jarvis's voice may be in the microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Voice {
    /// Jarvis has said nothing yet, or his echo can no longer arrive.
    Quiet,
    /// Text was given to the voice and it has not finished playing it.
    Speaking,
    /// The voice stopped at this instant.
    Stopped(Instant),
}

/// Tells Jarvis's echo from the user in transcripts.
///
/// Give it every sentence sent to the voice ([`said`](Self::said)) and the
/// instant the voice stops ([`stopped`](Self::stopped), on `tts.ended`),
/// then ask it about each transcript ([`judge`](Self::judge)).
#[derive(Debug, Clone)]
pub struct EchoFilter {
    settings: EchoSettings,
    voice: Voice,
    /// Jarvis's latest words, oldest first, folded by [`words::words`].
    spoken: VecDeque<String>,
    /// Characters in `spoken`.
    spoken_chars: usize,
}

impl EchoFilter {
    /// A filter that has heard Jarvis say nothing.
    ///
    /// # Errors
    ///
    /// [`EchoError::ShareOutOfRange`] when the share is not in `(0, 1]`.
    pub fn new(settings: EchoSettings) -> Result<Self, EchoError> {
        if !(settings.echo_share > 0.0 && settings.echo_share <= 1.0) {
            return Err(EchoError::ShareOutOfRange);
        }
        Ok(Self {
            settings,
            voice: Voice::Quiet,
            spoken: VecDeque::new(),
            spoken_chars: 0,
        })
    }

    /// Jarvis is saying `text` (a sentence given to the voice): its echo
    /// can arrive from now on until [`tail`](EchoSettings::tail) after the
    /// voice stops. The words of a previous turn are kept while their echo
    /// can still arrive, within [`kept_chars`](EchoSettings::kept_chars).
    pub fn said(&mut self, text: &str, now: Instant) {
        if !self.echo_possible(now) {
            self.spoken.clear();
            self.spoken_chars = 0;
        }
        self.voice = Voice::Speaking;
        for word in words::words(text) {
            self.spoken_chars += word.chars().count();
            self.spoken.push_back(word);
        }
        while self.spoken_chars > self.settings.kept_chars {
            let Some(oldest) = self.spoken.pop_front() else {
                break;
            };
            self.spoken_chars -= oldest.chars().count();
        }
    }

    /// The voice stopped at `now`: it ended, was cut, or had nothing to say
    /// it with. Its echo can arrive for [`tail`](EchoSettings::tail) more.
    pub fn stopped(&mut self, now: Instant) {
        if self.voice == Voice::Speaking {
            self.voice = Voice::Stopped(now);
        }
    }

    /// What the transcript `text`, heard at `now`, is.
    #[must_use]
    pub fn judge(&self, text: &str, now: Instant) -> Heard {
        let heard = words::words(text);
        let speaking = self.voice == Voice::Speaking;
        match heard.as_slice() {
            [] => return Heard::Nothing,
            [word] if word == STOP => return Heard::User,
            [word] if ANSWERS.contains(&word.as_str()) => {
                return if speaking { Heard::Echo } else { Heard::User };
            }
            _ => {}
        }
        if !self.echo_possible(now) {
            return Heard::User;
        }
        let found = heard
            .iter()
            .filter(|word| self.spoken.contains(word))
            .count();
        let echo = if heard.len() <= SHORT_PHRASE_WORDS {
            found == heard.len()
        } else {
            // Counts of a few hundred words at most: exact in `f32`.
            #[expect(
                clippy::cast_precision_loss,
                reason = "word counts stay far below 2^24"
            )]
            let share = found as f32 / heard.len() as f32;
            share >= self.settings.echo_share
        };
        if echo { Heard::Echo } else { Heard::User }
    }

    /// Whether Jarvis's echo can be in a transcript heard at `now`.
    fn echo_possible(&self, now: Instant) -> bool {
        match self.voice {
            Voice::Quiet => false,
            Voice::Speaking => true,
            Voice::Stopped(at) => now.saturating_duration_since(at) < self.settings.tail,
        }
    }
}
