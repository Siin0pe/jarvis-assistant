//! The short answers that count said alone, « oui », « non » and « stop »,
//! and when each counts.
//!
//! The rule: while Jarvis speaks, only « stop »
//! counts, and an answer is taken for his echo; once he has finished (the
//! « Je continue ? » card, the follow-up window), « oui » and « non » count
//! too. The echo filter and the recovery of a short take that gave no text
//! both read the answer here and apply [`ShortAnswer::counts`]. The echo
//! filter takes it from a single word only: a repeated answer heard back
//! (Jarvis's own « Non, non. ») stays under its short phrase rule, while the
//! recovery, which hears only the user's speech the stream gave no text
//! for, reads « stop, stop » as « stop ».
//!
//! Each language's spellings sit in its own module (`fr.rs`, `en.rs`).

mod en;
mod fr;
mod short;

use jarvis_protocol::Lang;
use jarvis_protocol::stop_words::STOP;

use crate::words::normalize_words;

pub use self::short::{JarvisVoice, ShortAnswer};

impl ShortAnswer {
    /// The answer `text`, written in `lang`, says alone: every word of it is
    /// the same answer, in any of its spellings (« Oui, oui. », « Nan »).
    /// `None` for anything else, a phrase with one other word included
    /// (« non merci »), and for two answers mixed.
    #[must_use]
    pub fn read(text: &str, lang: Lang) -> Option<Self> {
        Self::of_words(&normalize_words(text, lang))
    }

    /// The answer of a text already cut into words by [`normalize_words`].
    fn of_words(words: &[String]) -> Option<Self> {
        let mut answer = None;
        for word in words {
            let this = Self::of_word(word)?;
            if answer.is_some_and(|first| first != this) {
                return None;
            }
            answer = Some(this);
        }
        answer
    }

    /// The answer one word, cut as [`normalize_words`] cuts, says.
    pub(crate) fn of_word(word: &str) -> Option<Self> {
        if fr::YES.contains(&word) || en::YES.contains(&word) {
            Some(Self::Yes)
        } else if fr::NO.contains(&word) || en::NO.contains(&word) {
            Some(Self::No)
        } else if word == STOP {
            Some(Self::Stop)
        } else {
            None
        }
    }

    /// The word that says this answer in `lang`, as `voice.final` carries
    /// it.
    #[must_use]
    pub const fn word(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Fr => fr::word(self),
            Lang::En => en::word(self),
        }
    }

    /// The word `voice.final` carries for this answer, read from `text`.
    #[must_use]
    pub(crate) fn word_heard(self, _text: &str, lang: Lang) -> &'static str {
        self.word(lang)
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
    use super::{JarvisVoice, Lang, ShortAnswer};

    #[test]
    fn every_spelling_is_read_as_its_answer() {
        for (text, answer) in [
            ("Oui.", ShortAnswer::Yes),
            ("Ouais !", ShortAnswer::Yes),
            ("Yeah", ShortAnswer::Yes),
            ("yep", ShortAnswer::Yes),
            ("Non.", ShortAnswer::No),
            ("Nan", ShortAnswer::No),
            ("Nope.", ShortAnswer::No),
            ("Stop !", ShortAnswer::Stop),
        ] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), Some(answer), "{text}");
        }
    }

    #[test]
    fn only_stop_is_a_stop_word() {
        for text in ["Arrête !", "Arrête, arrête", "Stop, arrête.", "Stoppe !"] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), None, "{text}");
        }
        for text in ["Arrêt.", "Arrête la musique.", "Non, arrête", "Top !"] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), None, "{text}");
        }
    }

    #[test]
    fn stop_reads_back_as_stop() {
        assert_eq!(ShortAnswer::Stop.word_heard("Stop", Lang::Fr), "stop");
        assert_eq!(ShortAnswer::Yes.word_heard("Ouais", Lang::Fr), "oui");
    }

    #[test]
    fn a_repeated_answer_is_one_answer() {
        assert_eq!(
            ShortAnswer::read("Oui, oui.", Lang::Fr),
            Some(ShortAnswer::Yes)
        );
        assert_eq!(
            ShortAnswer::read("non non non", Lang::Fr),
            Some(ShortAnswer::No)
        );
        assert_eq!(
            ShortAnswer::read("Stop, stop!", Lang::En),
            Some(ShortAnswer::Stop)
        );
    }

    #[test]
    fn another_word_or_two_answers_mixed_are_no_answer() {
        for text in [
            "Non merci.",
            "oui non",
            "Stop ça",
            "Mets un minuteur",
            "",
            " …",
        ] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), None, "{text:?}");
        }
    }

    #[test]
    fn each_answer_reads_back_as_itself() {
        for answer in [ShortAnswer::Yes, ShortAnswer::No, ShortAnswer::Stop] {
            for lang in [Lang::Fr, Lang::En] {
                assert_eq!(ShortAnswer::read(answer.word(lang), lang), Some(answer));
            }
        }
        assert_eq!(ShortAnswer::Yes.word(Lang::Fr), "oui");
        assert_eq!(ShortAnswer::No.word(Lang::En), "no");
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

    #[test]
    fn stop_is_the_same_word_in_both_languages() {
        assert_eq!(ShortAnswer::Stop.word(Lang::Fr), "stop");
        assert_eq!(ShortAnswer::Stop.word(Lang::En), "stop");
    }
}
