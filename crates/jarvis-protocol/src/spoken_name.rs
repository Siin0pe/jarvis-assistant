//! The name « Jarvis » as speech recognition writes it: the one list of its
//! spellings, read by the wake's call rule in `jarvis-voice` and by the
//! direct commands in `jarvis-core`, so both hear the same name.
//!
//! Words are compared case folded and without accents, as each caller folds
//! its transcript.

/// The endings of the name, once repeated letters are reduced
/// (« Jarvisse » is `jarvise`), after `j` or `dj` and `arv`:
/// « Jarvis », « Jarvise » and « Jarvisse » (French spellings of the name),
/// « Jarvi » (how the French voices say « Jarvis »),
/// « Jarvys », « Jarviz », « Jarvie », « Jarvist », « Jarves », « Jarvez ».
const NAME_ENDINGS: &[&str] = &[
    "i", "is", "ise", "iz", "y", "ys", "ie", "ix", "ice", "ist", "iste", "es", "ez",
];

/// Other spellings of the name Nemotron writes, once repeated letters are
/// reduced (« J'avvis » is `javis`); « J'arvis » is read as one word,
/// `jarvis` (ADR-0080).
const SPELLINGS: &[&str] = &["javis", "jardis", "janvis"];

/// Whether `word`, case folded and without accents, is a sure spelling of
/// « Jarvis »: `j` or `dj`, `arv`, and an ending of the name, or
/// another spelling the recognizer writes; repeated letters and a straight
/// apostrophe do not count.
///
/// # Example
///
/// ```
/// use jarvis_protocol::spoken_name::is_spoken_name;
///
/// assert!(is_spoken_name("jarvisse"));
/// assert!(is_spoken_name("j'arvis"));
/// assert!(!is_spoken_name("jardin"));
/// ```
#[must_use]
pub fn is_spoken_name(word: &str) -> bool {
    let reduced = without_repeats(word);
    if SPELLINGS.contains(&reduced.as_str()) {
        return true;
    }
    let rest = reduced
        .strip_prefix("dj")
        .or_else(|| reduced.strip_prefix('j'));
    rest.and_then(|rest| rest.strip_prefix("arv"))
        .is_some_and(|ending| NAME_ENDINGS.contains(&ending))
}

/// Whether `word`, case folded and without accents, sounds like « Jarvis »
/// heard with another first sound: a sound of `onsets`, `a`, an optional
/// `r`, `v` and an ending of the name (« Travis », « Tavis », « Charvis »).
/// Such a word can be another name: the caller says where it counts.
///
/// # Example
///
/// ```
/// use jarvis_protocol::spoken_name::sounds_like_name;
///
/// assert!(sounds_like_name("travisse", &["tr"]));
/// assert!(!sounds_like_name("travail", &["tr"]));
/// ```
#[must_use]
pub fn sounds_like_name(word: &str, onsets: &[&str]) -> bool {
    let reduced = without_repeats(word);
    onsets.iter().any(|onset| {
        reduced
            .strip_prefix(onset)
            .and_then(|rest| rest.strip_prefix('a'))
            .map(|rest| rest.strip_prefix('r').unwrap_or(rest))
            .and_then(|rest| rest.strip_prefix('v'))
            .is_some_and(|ending| NAME_ENDINGS.contains(&ending))
    })
}

/// `word` without its apostrophes, each run of one letter reduced to one
/// (« jarvisse » is `jarvise`), as [`NAME_ENDINGS`] is written.
fn without_repeats(word: &str) -> String {
    let mut letters: Vec<char> = word.chars().filter(|c| *c != '\'').collect();
    letters.dedup();
    letters.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::is_spoken_name;

    #[test]
    fn spellings_of_the_name_are_reduced_before_they_are_compared() {
        for name in [
            "jarvis", "jarvise", "jarvisse", "jarviss", "jarvi", "djarvis", "jarvys", "javis",
            "javvis", "jardis", "jarvist", "jarves", "jarvice", "jarviste", "janvis", "jarvez",
            "j'arvis", "j'avvis",
        ] {
            assert!(is_spoken_name(name), "{name}");
        }
        for word in [
            "", "jarret", "jardin", "jarvik", "gervais", "jervis", "arrive", "jarive", "j'arrive",
        ] {
            assert!(!is_spoken_name(word), "{word}");
        }
    }
}
