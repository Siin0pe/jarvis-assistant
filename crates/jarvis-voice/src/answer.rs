//! The short answers that count said alone, « oui », « non » and « stop »,
//! and when each counts.
//!
//! The rule: while Jarvis speaks, only « stop »
//! counts, and an answer is taken for his echo; once he has finished (the
//! « Je continue ? » card, the follow-up window), « oui » and « non » count
//! too. The echo filter reads the answer here for a transcript of one
//! word; a short word recovered from the audio itself goes as heard, and
//! the echo filter judges it the same way.
//!
//! Only exact words count, one per language (`fr.rs`, `en.rs`): no spelling
//! list and no rewrite.

mod en;
mod fr;
mod short;

use jarvis_protocol::spoken_words::{Apostrophes, spoken_words};
use jarvis_protocol::stop_words::STOP;

pub use self::short::{JarvisVoice, ShortAnswer};

impl ShortAnswer {
    /// The answer one folded word ([`spoken_words`]) says: only exact forms
    /// count.
    pub(crate) fn of_word(word: &str) -> Option<Self> {
        if word == STOP {
            Some(Self::Stop)
        } else {
            fr::of_word(word).or_else(|| en::of_word(word))
        }
    }

    /// The answer `text` says alone: exactly one of its [`spoken_words`],
    /// case, accents and punctuation left out, as the core reads it.
    pub(crate) fn of_text(text: &str) -> Option<Self> {
        let mut words = spoken_words(text, Apostrophes::CutWords).into_iter();
        let word = words.next()?;
        if words.next().is_some() {
            return None;
        }
        Self::of_word(&word.key)
    }

    /// Whether this answer counts while the voice is as `voice` says: « stop »
    /// always, « oui » and « non » only once Jarvis has finished speaking.
    #[must_use]
    pub const fn counts(self, voice: JarvisVoice) -> bool {
        matches!((self, voice), (Self::Stop, _) | (_, JarvisVoice::Finished))
    }
}

#[cfg(test)]
mod tests {
    use super::{JarvisVoice, ShortAnswer};

    #[test]
    fn only_exact_words_are_short_answers() {
        for (word, answer) in [
            ("oui", ShortAnswer::Yes),
            ("yes", ShortAnswer::Yes),
            ("non", ShortAnswer::No),
            ("no", ShortAnswer::No),
            ("stop", ShortAnswer::Stop),
        ] {
            assert_eq!(ShortAnswer::of_word(word), Some(answer), "{word}");
        }
        for word in [
            "ouais", "ouai", "ouaip", "ouii", "nan", "nono", "yeah", "yep", "yup", "yea", "nope",
            "nah", "arrete", "stoppe",
        ] {
            assert_eq!(ShortAnswer::of_word(word), None, "{word}");
        }
    }

    #[test]
    fn a_lone_word_is_cut_from_a_transcript() {
        for (text, answer) in [
            ("oui", ShortAnswer::Yes),
            ("Oui.", ShortAnswer::Yes),
            (" non ! ", ShortAnswer::No),
            ("YES", ShortAnswer::Yes),
            ("Óui.", ShortAnswer::Yes),
            ("No.", ShortAnswer::No),
            ("Stop !", ShortAnswer::Stop),
        ] {
            assert_eq!(ShortAnswer::of_text(text), Some(answer), "{text:?}");
        }
        for text in [
            "",
            "…",
            "oui oui",
            "euh, oui",
            "ouais",
            "l'heure",
            "stop stop",
        ] {
            assert_eq!(ShortAnswer::of_text(text), None, "{text:?}");
        }
    }

    #[test]
    fn only_stop_is_a_stop_word() {
        for word in ["arrete", "arrete_arrete", "stop_arrete", "stoppe", "top"] {
            assert_eq!(ShortAnswer::of_word(word), None, "{word}");
        }
        assert_eq!(ShortAnswer::of_word("stop"), Some(ShortAnswer::Stop));
    }

    #[test]
    fn while_jarvis_speaks_only_stop_counts() {
        use JarvisVoice::{Finished, Speaking};
        assert!(ShortAnswer::Stop.counts(Speaking));
        assert!(!ShortAnswer::Yes.counts(Speaking));
        assert!(!ShortAnswer::No.counts(Speaking));
        assert!(ShortAnswer::Stop.counts(Finished));
        assert!(ShortAnswer::Yes.counts(Finished));
        assert!(ShortAnswer::No.counts(Finished));
    }
}
