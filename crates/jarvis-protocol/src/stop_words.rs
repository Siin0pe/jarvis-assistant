//! « stop », the one word that cuts Jarvis without the model, and the
//! helpers that compare a transcript with a phrase.
//!
//! Any other way of asking to stop is judged by the short model request
//! while Jarvis thinks or speaks; no list of them lives here.

use crate::spoken_name::is_spoken_name;

/// « stop », the only phrase that cuts Jarvis at once, without the model.
pub const STOP: &str = "stop";

/// The sounds of someone who hesitates, French then English, which change
/// neither a command nor a stop: « euh, stop ». « ah » and « oh » are not
/// here: « ah oui ? » is no « oui ».
pub const HESITATIONS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "hm", "mmh", "mh", "mm", "bah", "ben", "uh", "um",
];

/// Whether `said`, the words of a transcript, is nothing but `phrases`, each
/// split into words as `said` is, and Jarvis's name, in any order: « stop,
/// stop », « stop, Jarvis, stop ». True of no word at all.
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
/// « stop », « Jarvis, stop le minuteur ».
#[must_use]
pub fn opens_on<'a>(said: &[String], phrases: impl IntoIterator<Item = &'a Vec<String>>) -> bool {
    let name = said.iter().take_while(|word| is_spoken_name(word)).count();
    let rest = said.get(name..).unwrap_or_default();
    phrases.into_iter().any(|phrase| rest.starts_with(phrase))
}

#[cfg(test)]
mod tests {
    use super::{nothing_but, opens_on};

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
