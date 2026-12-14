//! Jarvis's own voice heard back in the microphone, recognized on the text.
//!
//! Echo cancellation removes most of the voice from the audio;
//! what is left can still be transcribed. The [`EchoFilter`] compares a
//! transcript with what Jarvis says or has just said: when most of its
//! words come from there, it is Jarvis's echo, ignored, so it neither cuts
//! the voice nor opens a turn.
//!
//! The rules:
//!
//! - a [`ShortAnswer`] said alone in one word (« stop », « oui », « non »,
//!   in any of their spellings) is the user's when it
//!   [counts](ShortAnswer::counts):
//!   « stop » always, « oui » and « non » once Jarvis has finished speaking;
//!   while he speaks they are taken for echo;
//! - a short phrase ([`SHORT_PHRASE_WORDS`] words or fewer) is echo only when
//!   all its words come from what Jarvis said, so it cuts him as soon as one
//!   word does not;
//! - a longer phrase is echo when its share of words found in what Jarvis
//!   said reaches [`EchoSettings::echo_share`].
//!
//! Jarvis's echo can arrive while he speaks and for [`EchoSettings::tail`]
//! after (the recognizer's delay and the room's reverberation); past it,
//! every transcript is the user's. In a transcript judged the user's, the
//! runs of his words in a row ([`ECHO_RUN_WORDS`]) are his echo between the
//! user's words, taken out of it ([`EchoFilter::without_echo`]).

mod strip;
mod words;

pub use strip::ECHO_RUN_WORDS;
pub(crate) use words::words;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId};

use crate::answer::{JarvisVoice, ShortAnswer};

/// Words a phrase has at most to be short: echo only when all its words
/// come from what Jarvis said (proposed from the corpus of `tests/echo.rs`).
pub const SHORT_PHRASE_WORDS: usize = 2;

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
    /// The proposed values: a share of 0.7, the middle of the
    /// range that classifies the corpus of `tests/echo.rs` (0.65 to 0.8;
    /// 0.6 took « et demain il fera beau », said over « il fait beau »,
    /// for echo); a tail of 6 s and 600 characters kept.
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

/// Whether Jarvis's voice may be in the microphone, and for which turn.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Voice {
    /// Jarvis has said nothing yet.
    Quiet,
    /// Text of this turn was given to the voice and it has not finished
    /// playing it.
    Speaking(TurnId),
    /// This turn's voice stopped at this instant.
    Stopped(TurnId, Instant),
}

impl Voice {
    /// The latest turn given text, if any.
    fn turn(&self) -> Option<&TurnId> {
        match self {
            Self::Quiet => None,
            Self::Speaking(turn) | Self::Stopped(turn, _) => Some(turn),
        }
    }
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
    /// The latest turn's words, all kept: its first sentence may still be
    /// playing when its last one is given.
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
        if self.voice.turn() != Some(turn_id) {
            let previous = std::mem::take(&mut self.current);
            if self.echo_possible(now) {
                self.keep_earlier(previous);
            } else {
                self.earlier.clear();
                self.earlier_chars = 0;
            }
        }
        self.voice = Voice::Speaking(turn_id.clone());
        self.current.extend(words::words(text, lang));
    }

    /// The voice of the turn `turn_id` stopped at `now`: its echo can arrive
    /// for [`tail`](EchoSettings::tail) more. Call it on the turn's
    /// `tts.ended` and again when the turn ends: a turn whose voice never
    /// sounded (no voice for its language, a synthesis that failed) has no
    /// `tts.ended`, and a second call changes nothing. Neither does the end
    /// of a turn earlier than the latest one given text.
    pub fn stopped(&mut self, turn_id: &TurnId, now: Instant) {
        if self.voice == Voice::Speaking(turn_id.clone()) {
            self.voice = Voice::Stopped(turn_id.clone(), now);
        }
    }

    /// What the transcript `text`, heard in `lang` at `now`, is.
    #[must_use]
    pub fn judge(&self, text: &str, lang: Lang, now: Instant) -> Heard {
        if !self.echo_possible(now) {
            // Jarvis is not speaking: only a transcript without words is
            // not the user's.
            return if text.chars().any(char::is_alphanumeric) {
                Heard::User
            } else {
                Heard::Nothing
            };
        }
        self.judge_words(&words::words(text, lang))
    }

    /// What the words of `text` heard in `lang` at `now` after its first
    /// `echo` words are, those being Jarvis's echo already: the rest of an
    /// utterance that began on his voice is judged as a transcript of its
    /// own. The speech detector hears what the echo canceller leaves of his
    /// voice as speech, so the user's words often come in the utterance of
    /// his echo, and judged with it, one new word among ten of his would be
    /// echo.
    #[must_use]
    pub fn judge_after(&self, text: &str, echo: usize, lang: Lang, now: Instant) -> Heard {
        let heard = words::words(text, lang);
        match heard.get(echo..) {
            Some([]) | None if heard.is_empty() => Heard::Nothing,
            Some([]) | None => Heard::Echo,
            Some(rest) if self.echo_possible(now) => self.judge_words(rest),
            Some(_) => Heard::User,
        }
    }

    /// The words of `text`, heard in `lang`, and how many past its first
    /// `skip` are not Jarvis's: neither in what he says or has just said, or
    /// « stop » in one of its spellings, which is the user's whatever he
    /// said.
    #[must_use]
    pub fn unsaid_after(&self, text: &str, skip: usize, lang: Lang) -> (usize, usize) {
        let heard = words::words(text, lang);
        let unsaid = heard
            .get(skip..)
            .unwrap_or_default()
            .iter()
            .filter(|word| {
                ShortAnswer::of_word(word) == Some(ShortAnswer::Stop) || !self.said_word(word)
            })
            .count();
        (heard.len(), unsaid)
    }

    /// Whether Jarvis says or has just said `word`.
    fn said_word(&self, word: &str) -> bool {
        self.current
            .iter()
            .chain(&self.earlier)
            .any(|said| said == word)
    }

    /// What `heard`, words of a transcript heard while Jarvis's echo can
    /// arrive, is.
    fn judge_words(&self, heard: &[String]) -> Heard {
        if heard.is_empty() {
            return Heard::Nothing;
        }
        // One word only: Jarvis's own « Non, non. » heard back stays under
        // the short phrase rule below.
        if let [word] = heard
            && let Some(answer) = ShortAnswer::of_word(word)
        {
            let voice = if matches!(self.voice, Voice::Speaking(_)) {
                JarvisVoice::Speaking
            } else {
                JarvisVoice::Finished
            };
            return if answer.counts(voice) {
                Heard::User
            } else {
                Heard::Echo
            };
        }
        let found = heard.iter().filter(|word| self.said_word(word)).count();
        // A short phrase is echo only when all its words are Jarvis's.
        let needed = if heard.len() <= SHORT_PHRASE_WORDS {
            1.0
        } else {
            self.settings.echo_share
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "word counts stay far below 2^24, exact in f32"
        )]
        let share = found as f32 / heard.len() as f32;
        if share >= needed {
            Heard::Echo
        } else {
            Heard::User
        }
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
        match &self.voice {
            Voice::Quiet => false,
            Voice::Speaking(_) => true,
            Voice::Stopped(_, at) => now.saturating_duration_since(*at) < self.settings.tail,
        }
    }
}

/// `text` without its first `skip` words as the [`EchoFilter`] counts them
/// in `lang`: from the first whitespace-separated piece that holds a word
/// past them, so a piece cut into several words (« l'heure ») is kept whole.
/// Empty when `text` has no more words.
#[must_use]
pub(crate) fn after_words(text: &str, skip: usize, lang: Lang) -> &str {
    if skip == 0 {
        return text;
    }
    let mut counted = 0;
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| !c.is_whitespace()) {
        let piece = &rest[start..];
        let end = piece.find(char::is_whitespace).unwrap_or(piece.len());
        let in_piece = words::words(&piece[..end], lang).len();
        if counted + in_piece > skip {
            return piece;
        }
        counted += in_piece;
        rest = &piece[end..];
    }
    ""
}
