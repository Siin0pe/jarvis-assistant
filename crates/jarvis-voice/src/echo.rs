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

use jarvis_protocol::{Lang, TurnId};

/// Words a phrase has at most to be short: echo only when all its words
/// come from what Jarvis said (JAR-104, proposed from the corpus of
/// `tests/echo.rs`).
pub const SHORT_PHRASE_WORDS: usize = 2;

/// The word that always counts, said alone.
const STOP: &str = "stop";

/// Answers that count alone once Jarvis has finished speaking: French and
/// English, as [`words::words`] folds them.
const ANSWERS: [&str; 4] = ["oui", "non", "yes", "no"];

/// The settings of an [`EchoFilter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EchoSettings {
    /// Share of a phrase's words, in `(0, 1]`, found in what Jarvis said
    /// from which a phrase longer than [`SHORT_PHRASE_WORDS`] is echo.
    pub echo_share: f32,
    /// How long after Jarvis stopped speaking his echo can still arrive.
    pub tail: Duration,
    /// Characters of earlier turns' latest words kept to compare with, at
    /// most, while their echo can arrive. The current turn's words are all
    /// kept.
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
    /// Jarvis has said nothing yet.
    Quiet,
    /// Text was given to the voice and it has not finished playing it.
    Speaking,
    /// The voice stopped at this instant.
    Stopped(Instant),
}

/// Tells Jarvis's echo from the user in transcripts.
///
/// Give it every sentence sent to the voice ([`said`](Self::said)) and the
/// end of each turn's voice ([`stopped`](Self::stopped)), then ask it about
/// each transcript ([`judge`](Self::judge)).
#[derive(Debug, Clone, PartialEq)]
pub struct EchoFilter {
    settings: EchoSettings,
    voice: Voice,
    /// The latest turn given to [`said`](Self::said).
    turn: Option<TurnId>,
    /// That turn's words, all kept: its first sentence may still be playing
    /// when its last one is given.
    current: Vec<String>,
    /// Earlier turns' latest words whose echo can still arrive, oldest
    /// first, [`kept_chars`](EchoSettings::kept_chars) at most.
    earlier: VecDeque<String>,
    /// Characters in `earlier`.
    earlier_chars: usize,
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
            turn: None,
            current: Vec::new(),
            earlier: VecDeque::new(),
            earlier_chars: 0,
        })
    }

    /// Jarvis is saying `text`, in `lang`, for the turn `turn_id` (a
    /// sentence given to the voice): its echo can arrive from now on until
    /// [`tail`](EchoSettings::tail) after this turn's voice
    /// [`stopped`](Self::stopped). The words of an earlier turn are kept
    /// while their echo can still arrive, within
    /// [`kept_chars`](EchoSettings::kept_chars).
    pub fn said(&mut self, turn_id: &TurnId, text: &str, lang: Lang, now: Instant) {
        if self.turn.as_ref() != Some(turn_id) {
            let previous = std::mem::take(&mut self.current);
            if self.echo_possible(now) {
                self.keep_earlier(previous);
            } else {
                self.earlier.clear();
                self.earlier_chars = 0;
            }
            self.turn = Some(turn_id.clone());
        }
        self.voice = Voice::Speaking;
        self.current.extend(words::words(text, lang));
    }

    /// The voice of the turn `turn_id` stopped at `now`: it played its last
    /// sound (`tts.ended`) or was cut. Its echo can arrive for
    /// [`tail`](EchoSettings::tail) more. A turn whose voice never sounded
    /// (no voice for its language, a synthesis that failed) has no
    /// `tts.ended`: its caller reports it here when the turn ends, or Jarvis
    /// stays speaking for the filter. An earlier turn's end, arriving once a
    /// later turn was given text, changes nothing.
    pub fn stopped(&mut self, turn_id: &TurnId, now: Instant) {
        if self.turn.as_ref() == Some(turn_id) && self.voice == Voice::Speaking {
            self.voice = Voice::Stopped(now);
        }
    }

    /// What the transcript `text`, heard in `lang` at `now`, is.
    #[must_use]
    pub fn judge(&self, text: &str, lang: Lang, now: Instant) -> Heard {
        let heard = words::words(text, lang);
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
            .filter(|word| self.current.contains(word) || self.earlier.contains(word))
            .count();
        let echo = if heard.len() <= SHORT_PHRASE_WORDS {
            found == heard.len()
        } else {
            #[expect(
                clippy::cast_precision_loss,
                reason = "word counts stay far below 2^24, exact in f32"
            )]
            let share = found as f32 / heard.len() as f32;
            share >= self.settings.echo_share
        };
        if echo { Heard::Echo } else { Heard::User }
    }

    /// Adds a finished turn's words to the earlier ones, then forgets the
    /// oldest past [`kept_chars`](EchoSettings::kept_chars).
    fn keep_earlier(&mut self, words: Vec<String>) {
        for word in words {
            self.earlier_chars += word.chars().count();
            self.earlier.push_back(word);
        }
        while self.earlier_chars > self.settings.kept_chars {
            let Some(oldest) = self.earlier.pop_front() else {
                break;
            };
            self.earlier_chars -= oldest.chars().count();
        }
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
