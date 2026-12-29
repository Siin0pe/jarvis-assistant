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

use std::sync::LazyLock;

use jarvis_protocol::Lang;
use jarvis_protocol::stop_words::{ARRETE, OverVoice, STOP_PHRASES, over_voice};

use crate::words::{fold, normalize_words};

pub use self::short::{JarvisVoice, ShortAnswer};

/// Each `OverVoice::CutsUnsaid` phrase with its words split by
/// [`normalize_words`], built once.
static UNSAID_STOPS: LazyLock<Vec<(&'static str, Vec<String>)>> = LazyLock::new(|| {
    STOP_PHRASES
        .iter()
        .filter(|(_, over)| *over == OverVoice::CutsUnsaid)
        .filter_map(|&(phrase, _)| {
            let words = normalize_words(phrase, Lang::Fr);
            (!words.is_empty()).then_some((phrase, words))
        })
        .collect()
});

/// Each `OverVoice::CutsUnsaid` phrase with its words folded without
/// accents, as [`crate::echo::words`] writes them.
static FOLDED_UNSAID_STOPS: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| {
    UNSAID_STOPS
        .iter()
        .map(|(_, words)| words.iter().map(|word| fold(word)).collect())
        .collect()
});

/// Whether `words`, folded without accents as [`crate::echo::words`] writes
/// them, is non-empty and made only of `OverVoice::CutsUnsaid` phrases.
pub(crate) fn is_folded_unsaid_stop(words: &[String]) -> bool {
    if words.is_empty()
        || !FOLDED_UNSAID_STOPS
            .iter()
            .any(|phrase| words.starts_with(phrase))
    {
        return false;
    }
    let mut ends = vec![false; words.len() + 1];
    ends[0] = true;
    for start in 0..words.len() {
        if !ends[start] {
            continue;
        }
        let rest = &words[start..];
        for phrase in &*FOLDED_UNSAID_STOPS {
            if rest.starts_with(phrase) {
                ends[start + phrase.len()] = true;
            }
        }
    }
    ends[words.len()]
}

/// Whether `words`, split by [`normalize_words`], is non-empty and made
/// only of stops that cut while Jarvis speaks (`Cuts`, `CutsReadWhole`,
/// `CutsUnsaid`).
fn is_speaking_stop(words: &[String]) -> bool {
    if words.is_empty() {
        return false;
    }
    let mut ends = vec![false; words.len() + 1];
    ends[0] = true;
    for start in 0..words.len() {
        if !ends[start] {
            continue;
        }
        let rest = &words[start..];
        if matches!(
            over_voice(&rest[0]),
            Some(OverVoice::Cuts | OverVoice::CutsReadWhole)
        ) {
            ends[start + 1] = true;
        }
        for (_, phrase) in &*UNSAID_STOPS {
            if rest.starts_with(phrase) {
                ends[start + phrase.len()] = true;
            }
        }
    }
    ends[words.len()]
}

/// The first `OverVoice::CutsUnsaid` phrase present in `words`, as written
/// in [`STOP_PHRASES`].
fn unsaid_stop_phrase(words: &[String]) -> Option<&'static str> {
    for start in 0..words.len() {
        let rest = &words[start..];
        if let Some((phrase, _)) = UNSAID_STOPS
            .iter()
            .find(|(_, phrase_words)| rest.starts_with(phrase_words))
        {
            return Some(*phrase);
        }
    }
    None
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

    /// The answer `text`, written in `lang`, says alone while the voice is
    /// as `voice` says: [`read`](Self::read) when it counts, plus
    /// `OverVoice::CutsUnsaid` phrases while Jarvis speaks.
    #[must_use]
    pub(crate) fn read_for(text: &str, lang: Lang, voice: JarvisVoice) -> Option<Self> {
        if let Some(answer) = Self::read(text, lang) {
            return answer.counts(voice).then_some(answer);
        }
        (voice == JarvisVoice::Speaking && is_speaking_stop(&normalize_words(text, lang)))
            .then_some(Self::Stop)
    }

    /// The answer of a text already cut into words by [`normalize_words`].
    fn of_words(words: &[String]) -> Option<Self> {
        let mut answer = None;
        for word in words {
            let this = if over_voice(word) == Some(OverVoice::CutsReadWhole) {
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
        if fr::YES.contains(&word) || en::YES.contains(&word) {
            Some(Self::Yes)
        } else if fr::NO.contains(&word) || en::NO.contains(&word) {
            Some(Self::No)
        } else if over_voice(word) == Some(OverVoice::Cuts) {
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

    /// The word `voice.final` carries for this answer, read from `text`:
    /// [`word`](Self::word), but a stop said without « stop » itself keeps
    /// « arrête » or its `OverVoice::CutsUnsaid` phrase (« attends »,
    /// « tais-toi », « chut »). The echo filter takes « stop » for the
    /// user's whatever Jarvis says, and drops the others when Jarvis has
    /// just said them.
    #[must_use]
    pub(crate) fn word_heard(self, text: &str, lang: Lang) -> &'static str {
        if self != Self::Stop {
            return self.word(lang);
        }
        let words = normalize_words(text, lang);
        if words.iter().any(|w| over_voice(w) == Some(OverVoice::Cuts)) {
            return self.word(lang);
        }
        if !words.is_empty() && words.iter().all(|w| w == ARRETE) {
            return ARRETE;
        }
        unsaid_stop_phrase(&words).unwrap_or_else(|| self.word(lang))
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

    /// The recognizer writes « Arrête, arrête » for a « Stop,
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

    /// The echo filter reads one word of what it heard: « arrête » and the
    /// `OverVoice::CutsUnsaid` phrases are not answers there, so they are
    /// echo when Jarvis said them.
    #[test]
    fn arrete_and_unsaid_stops_are_not_words_of_the_echo_filter() {
        for word in [
            "arrête", "arrete", "attends", "chut", "tais", "toi", "silence",
        ] {
            assert_eq!(ShortAnswer::of_word(word), None, "{word}");
        }
    }

    #[test]
    fn attends_tais_toi_and_chut_count_only_while_jarvis_speaks() {
        use JarvisVoice::{Finished, Speaking};
        for (text, kept) in [
            ("Attends !", "attends"),
            ("Attends, attends.", "attends"),
            ("Tais-toi !", "tais-toi"),
            ("Tais toi, tais-toi.", "tais-toi"),
            ("Chut !", "chut"),
            ("Chut, chut.", "chut"),
        ] {
            assert_eq!(
                ShortAnswer::read_for(text, Lang::Fr, Speaking),
                Some(ShortAnswer::Stop),
                "{text}"
            );
            assert_eq!(ShortAnswer::Stop.word_heard(text, Lang::Fr), kept, "{text}");
            assert_eq!(
                ShortAnswer::read_for(text, Lang::Fr, Finished),
                None,
                "{text}"
            );
            assert_eq!(ShortAnswer::read(text, Lang::Fr), None, "{text}");
        }
        assert_eq!(
            ShortAnswer::read_for("Stop, attends.", Lang::Fr, Speaking),
            Some(ShortAnswer::Stop)
        );
        assert_eq!(
            ShortAnswer::Stop.word_heard("Stop, attends.", Lang::Fr),
            "stop"
        );
        for rejected in [
            "Silence !",
            "Chute.",
            "Tais.",
            "Toi.",
            "Attends une seconde.",
            "Non, attends.",
            "",
        ] {
            assert_eq!(
                ShortAnswer::read_for(rejected, Lang::Fr, Speaking),
                None,
                "{rejected:?}"
            );
        }
        // « arrête » keeps its behaviour in both voice states.
        assert_eq!(
            ShortAnswer::read_for("Arrête !", Lang::Fr, Speaking),
            Some(ShortAnswer::Stop)
        );
        assert_eq!(
            ShortAnswer::read_for("Arrête !", Lang::Fr, Finished),
            Some(ShortAnswer::Stop)
        );
    }

    #[test]
    fn folded_unsaid_stops_match_only_those_phrases_alone() {
        let split = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
        for yes in [
            "attends",
            "chut",
            "tais toi",
            "chut chut",
            "tais toi tais toi",
        ] {
            assert!(is_folded_unsaid_stop(&split(yes)), "{yes}");
        }
        assert!(!is_folded_unsaid_stop(&[]));
        for no in [
            "tais",
            "toi",
            "chute",
            "attends seconde",
            "arrete",
            "silence",
            "stop",
        ] {
            assert!(!is_folded_unsaid_stop(&split(no)), "{no}");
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
