//! The words that ask Jarvis to stop, French and English: the one list of
//! them, read by the direct commands in `jarvis-core`, and by the short
//! answers and the second pass of the recognition in `jarvis-voice`.
//!
//! Phrases are written as said; each caller folds them as it folds its
//! transcript.

use crate::spoken_name::is_spoken_name;

/// « stop », the word `voice.final` carries for a stop.
pub const STOP: &str = "stop";

/// « arrête », kept as it is in `voice.final` when a stop is said only so.
pub const ARRETE: &str = "arrête";

/// What one word of a stop does, heard over Jarvis's voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverVoice {
    /// Cuts him, said alone.
    Cuts,
    /// Counts as « stop » in a short answer read whole, never in the one
    /// word the echo filter reads: Jarvis may say it himself.
    CutsReadWhole,
    /// Does not cut him on its own: it can be his echo, or it is a phrase of
    /// several words.
    NoCut,
}

/// The phrases that ask Jarvis to stop, French then English, and what each
/// does over his voice. Keep the list short: anything else goes to the model.
pub const STOP_PHRASES: &[(&str, OverVoice)] = &[
    (STOP, OverVoice::Cuts),
    // The imperative of « stopper » too.
    ("stoppe", OverVoice::Cuts),
    ("stopp", OverVoice::Cuts),
    ("stop toi", OverVoice::NoCut),
    ("stoppe-toi", OverVoice::NoCut),
    ("tais-toi", OverVoice::NoCut),
    ("taisez-vous", OverVoice::NoCut),
    ("chut", OverVoice::NoCut),
    ("attends", OverVoice::NoCut),
    // The imperative only: Jarvis says « arrêt » too.
    (ARRETE, OverVoice::CutsReadWhole),
    ("arrête-toi", OverVoice::NoCut),
    ("arrêtes", OverVoice::NoCut),
    ("arrêtes-toi", OverVoice::NoCut),
    ("arrêtez", OverVoice::NoCut),
    ("arrêtez-vous", OverVoice::NoCut),
    ("silence", OverVoice::NoCut),
    ("ça suffit", OverVoice::NoCut),
    ("wait", OverVoice::NoCut),
    ("stop it", OverVoice::NoCut),
    ("stop talking", OverVoice::NoCut),
    ("shut up", OverVoice::NoCut),
    ("be quiet", OverVoice::NoCut),
    ("quiet", OverVoice::NoCut),
    ("hush", OverVoice::NoCut),
    ("shush", OverVoice::NoCut),
    ("enough", OverVoice::NoCut),
    ("that's enough", OverVoice::NoCut),
];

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

#[cfg(test)]
mod tests {
    use super::{OverVoice, STOP_PHRASES, nothing_but, over_voice};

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
        assert_eq!(over_voice("attends"), Some(OverVoice::NoCut));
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
}
