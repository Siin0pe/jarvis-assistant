//! The words that ask Jarvis to stop, each language in its own module
//! (`fr.rs`, `en.rs`): the one list of them, read by the direct commands in
//! `jarvis-core`, and by the short answers and the second pass of the
//! recognition in `jarvis-voice`.
//!
//! Phrases are written as said; each caller folds them as it folds its
//! transcript.

mod en;
mod fr;
mod phrase;

use std::sync::LazyLock;

use crate::spoken_name::is_spoken_name;

pub use self::phrase::{ARRETE, OverVoice, STOP};

/// The phrases that ask Jarvis to stop, French then English, and what each
/// does over his voice. Keep the list short: anything else goes to the model.
pub static STOP_PHRASES: LazyLock<Vec<(&'static str, OverVoice)>> =
    LazyLock::new(|| fr::PHRASES.iter().chain(en::PHRASES).copied().collect());

/// What `word`, lower case with its accents, does over Jarvis's voice when
/// it is a stop of one word, `None` when it is none.
#[must_use]
pub fn over_voice(word: &str) -> Option<OverVoice> {
    STOP_PHRASES
        .iter()
        .find(|(phrase, _)| *phrase == word)
        .map(|(_, over)| *over)
}

/// Whether `said`, the words of a transcript, is nothing but `phrases`, each
/// split into words as `said` is, and Jarvis's name, in any order: « stop,
/// stop », « tais-toi, Jarvis, tais-toi ». True of no word at all.
#[must_use]
pub fn nothing_but<'a>(
    said: &[String],
    phrases: impl IntoIterator<Item = &'a Vec<String>>,
) -> bool {
    let phrases: Vec<&[String]> = phrases.into_iter().map(Vec::as_slice).collect();
    // `ends[i]`: the first `i` words are such phrases.
    let mut ends = vec![false; said.len() + 1];
    if let Some(start) = ends.first_mut() {
        *start = true;
    }
    for start in 0..said.len() {
        if !ends.get(start).copied().unwrap_or(false) {
            continue;
        }
        let rest = said.get(start..).unwrap_or_default();
        let lengths = phrases
            .iter()
            .filter(|phrase| rest.starts_with(phrase))
            .map(|phrase| phrase.len())
            .chain(rest.first().filter(|word| is_spoken_name(word)).map(|_| 1));
        for length in lengths {
            if let Some(end) = ends.get_mut(start + length) {
                *end = true;
            }
        }
    }
    ends.last().copied().unwrap_or(false)
}

/// Whether `said` opens on one of `phrases`, Jarvis's name alone before it:
/// « stop », « Jarvis, arrête le minuteur ».
#[must_use]
pub fn opens_on<'a>(said: &[String], phrases: impl IntoIterator<Item = &'a Vec<String>>) -> bool {
    let name = said.iter().take_while(|word| is_spoken_name(word)).count();
    let rest = said.get(name..).unwrap_or_default();
    phrases.into_iter().any(|phrase| rest.starts_with(phrase))
}

#[cfg(test)]
mod tests {
    use super::{OverVoice, STOP_PHRASES, nothing_but, opens_on, over_voice};

    /// « arrête », « attends » and « silence » can be Jarvis's echo: a word
    /// added to those that cut him is a choice made here.
    #[test]
    fn only_stop_cuts_jarvis_on_one_word() {
        let of = |wanted: OverVoice| {
            STOP_PHRASES
                .iter()
                .filter(|(_, over)| *over == wanted)
                .map(|(phrase, _)| *phrase)
                .collect::<Vec<_>>()
        };
        assert_eq!(of(OverVoice::Cuts), ["stop", "stoppe", "stopp"]);
        assert_eq!(of(OverVoice::CutsReadWhole), ["arrête"]);
        assert_eq!(of(OverVoice::CutsUnsaid), ["tais-toi", "chut", "attends"]);
        assert_eq!(over_voice("silence"), Some(OverVoice::NoCut));
        assert_eq!(over_voice("top"), None);
    }

    #[test]
    fn phrases_and_the_name_in_any_order_are_nothing_but_them() {
        let split = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let phrases = [split("stop"), split("shut up")];
        for said in ["stop", "shut up stop", "jarvis stop jarvisse shut up"] {
            assert!(nothing_but(&split(said), &phrases), "{said}");
        }
        for said in ["stop it", "shut", "up shut", "stop the music"] {
            assert!(!nothing_but(&split(said), &phrases), "{said}");
        }
    }

    #[test]
    fn a_stop_opens_a_sentence_after_the_name_only() {
        let split = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let phrases = [split("stop"), split("shut up")];
        for said in ["stop", "stop the music", "jarvis jarvisse shut up now"] {
            assert!(opens_on(&split(said), &phrases), "{said}");
        }
        for said in ["jarvis", "please stop", "shut the door", "do not stop", ""] {
            assert!(!opens_on(&split(said), &phrases), "{said}");
        }
    }
}
