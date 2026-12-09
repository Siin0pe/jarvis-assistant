//! The short answers that count said alone, « oui », « non » and « stop »,
//! and when each counts (JAR-98, JAR-104).
//!
//! The rule, decided on 5 December 2026: while Jarvis speaks, only « stop »
//! counts, and an answer is taken for his echo; once he has finished (the
//! « Je continue ? » card, the follow-up window), « oui » and « non » count
//! too. The echo filter and the recovery of a short take that gave no text
//! both read the answer here and apply [`ShortAnswer::counts`]. The echo
//! filter takes it from a single word only: a repeated answer heard back
//! (Jarvis's own « Non, non. ») stays under its short phrase rule, while the
//! recovery, which hears only the user's speech the stream gave no text
//! for, reads « stop, stop » as « stop ».

use jarvis_protocol::Lang;

use crate::words::normalize_words;

/// Spellings of « oui », as [`normalize_words`] writes them, French and English. A
/// recognizer writes the casual forms too (Kobi's `oui_ou_non`, KOB-197).
const YES: [&str; 10] = [
    "oui", "ouais", "ouai", "ouaip", "ouii", "yes", "yeah", "yep", "yup", "yea",
];

/// Spellings of « non », French and English.
const NO: [&str; 6] = ["non", "nan", "no", "nope", "nah", "nono"];

/// Spellings of « stop »: the imperative of « stopper » too.
const STOP: [&str; 3] = ["stop", "stoppe", "stopp"];

/// The French way of saying it that counts in a text read whole, never in
/// the one word the echo filter reads (JAR-165). The imperative only: Jarvis
/// says « arrêt » too.
const STOP_FR: &str = "arrête";

/// A short answer said alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortAnswer {
    /// « oui », « yes ».
    Yes,
    /// « non », « no ».
    No,
    /// « stop »: cuts Jarvis.
    Stop,
}

/// Whether Jarvis's voice is playing, for [`ShortAnswer::counts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JarvisVoice {
    /// The voice is playing a sentence.
    Speaking,
    /// The voice has finished, was cut or never started.
    Finished,
}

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
            let this = if word == STOP_FR {
                Self::Stop
            } else {
                Self::of_word(word)?
            };
            if answer.is_some_and(|first| first != this) {
                return None;
            }
            answer = Some(this);
        }
        answer
    }

    /// The answer one word, cut as [`normalize_words`] cuts, says.
    pub(crate) fn of_word(word: &str) -> Option<Self> {
        if YES.contains(&word) {
            Some(Self::Yes)
        } else if NO.contains(&word) {
            Some(Self::No)
        } else if STOP.contains(&word) {
            Some(Self::Stop)
        } else {
            None
        }
    }

    /// The word that says this answer in `lang`, as `voice.final` carries
    /// it.
    #[must_use]
    pub const fn word(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Yes, Lang::Fr) => "oui",
            (Self::Yes, Lang::En) => "yes",
            (Self::No, Lang::Fr) => "non",
            (Self::No, Lang::En) => "no",
            (Self::Stop, _) => "stop",
        }
    }

    /// The word `voice.final` carries for this answer, read from `text`:
    /// [`word`](Self::word), but a stop said only as « arrête » stays that
    /// word. The echo filter takes « stop » for the user's whatever Jarvis
    /// says; « arrête » it drops when Jarvis has just said it (JAR-165).
    #[must_use]
    pub(crate) fn word_heard(self, text: &str, lang: Lang) -> &'static str {
        if self == Self::Stop && normalize_words(text, lang).iter().all(|w| w == STOP_FR) {
            STOP_FR
        } else {
            self.word(lang)
        }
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
    use super::*;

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
            ("STOPPE", ShortAnswer::Stop),
        ] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), Some(answer), "{text}");
        }
    }

    /// JAR-165: the recognizer writes « Arrête, arrête » for a « Stop,
    /// arrête. » said over Jarvis.
    #[test]
    fn a_take_that_says_arrete_is_a_stop() {
        for text in ["Arrête !", "Arrête, arrête", "Stop, arrête."] {
            assert_eq!(
                ShortAnswer::read(text, Lang::Fr),
                Some(ShortAnswer::Stop),
                "{text}"
            );
        }
        for text in ["Arrêt.", "Arrête la musique.", "Non, arrête", "Top !"] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), None, "{text}");
        }
    }

    #[test]
    fn a_stop_said_only_as_arrete_stays_that_word() {
        let word = |text| ShortAnswer::Stop.word_heard(text, Lang::Fr);
        assert_eq!(word("Arrête, arrête"), "arrête");
        assert_eq!(word("Stop, arrête."), "stop");
        assert_eq!(word("Stoppe !"), "stop");
        assert_eq!(ShortAnswer::Yes.word_heard("Ouais", Lang::Fr), "oui");
    }

    /// The echo filter reads one word of what it heard: « arrête » is not an
    /// answer there, so it is echo when Jarvis said it.
    #[test]
    fn arrete_is_not_a_word_of_the_echo_filter() {
        for word in ["arrête", "arrete"] {
            assert_eq!(ShortAnswer::of_word(word), None, "{word}");
        }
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
