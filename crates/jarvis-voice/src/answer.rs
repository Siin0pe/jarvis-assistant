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

/// French ways of saying it that count in a text read whole, never in the
/// one word the echo filter reads: Jarvis says « arrêt » too (JAR-165).
const STOP_FR: [&str; 4] = ["arrête", "arrêtez", "arrêtes", "arrêt"];

/// What the recognizer writes for a clipped « stop » (« Top arrêt »): a stop
/// only beside a real one, since « top » alone means « great » (JAR-165).
const CLIPPED_STOP: &str = "top";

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
        let mut clipped = false;
        for word in words {
            if word == CLIPPED_STOP {
                clipped = true;
                continue;
            }
            let this = if STOP_FR.contains(&word.as_str()) {
                Self::Stop
            } else {
                Self::of_word(word)?
            };
            if answer.is_some_and(|first| first != this) {
                return None;
            }
            answer = Some(this);
        }
        answer.filter(|&answer| !clipped || answer == Self::Stop)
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

    /// JAR-165: « Stop, arrête. » over Jarvis is what the recognizer writes
    /// « Arrête, arrête » or « Top arrêt ».
    #[test]
    fn a_take_that_says_to_stop_in_french_is_a_stop() {
        for text in [
            "Arrête !",
            "Arrêtez.",
            "Arrête, arrête",
            "Stop, arrête.",
            "Top arrêt",
            "Top, arrête, top arrêt",
        ] {
            assert_eq!(
                ShortAnswer::read(text, Lang::Fr),
                Some(ShortAnswer::Stop),
                "{text}"
            );
        }
    }

    #[test]
    fn top_alone_or_a_longer_phrase_is_no_stop() {
        for text in [
            "Top !",
            "Top top",
            "Arrête la musique.",
            "Top oui",
            "Non, arrête",
        ] {
            assert_eq!(ShortAnswer::read(text, Lang::Fr), None, "{text}");
        }
    }

    /// The echo filter reads one word of what it heard, and Jarvis says
    /// « arrêt » too: those forms count in a take only.
    #[test]
    fn the_french_forms_are_not_words_of_the_echo_filter() {
        for word in ["arrête", "arrete", "arrêt", "arret", "top"] {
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
