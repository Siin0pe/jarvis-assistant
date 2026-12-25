//! Words the recognizer writes wrong the same way each time, put right where
//! what it wrote is no French: « un minute heure » is « un minuteur »
//! (JAR-526). Pure text, apart from sherpa-onnx.

/// The word the recognizer misses.
const TIMER: &str = "minuteur";

/// Ways it writes [`TIMER`] in one word.
const MISSPELT: &[&str] = &["miniteur", "minuteure", "minutheure"];

/// Masculine words that stand before [`TIMER`], and never before « minute ».
const MASCULINE: &[&str] = &[
    "un", "le", "mon", "ton", "ce", "du", "au", "petit", "nouveau",
];

/// `text` with each misheard « minuteur » written right. « Une minute » and
/// « dix minutes, heure de Paris » stay as they are.
pub(super) fn corrected(text: String) -> String {
    // Every partial text comes here: most hold nothing to put right.
    if !text.split(' ').any(|word| {
        let word = bare(word);
        word == "minute" || MISSPELT.contains(&word.as_str())
    }) {
        return text;
    }
    let words: Vec<&str> = text.split(' ').collect();
    let mut right: Vec<String> = Vec::with_capacity(words.len());
    let mut at = 0;
    while let Some(word) = words.get(at) {
        let before = at.checked_sub(1).and_then(|at| words.get(at));
        let two_words = word.eq_ignore_ascii_case("minute")
            && before.is_some_and(|before| MASCULINE.contains(&bare(before).as_str()))
            && words
                .get(at + 1)
                .is_some_and(|next| ["heure", "heures", "eur"].contains(&bare(next).as_str()));
        if two_words {
            right.push(timer(words[at + 1]));
            at += 2;
        } else if MISSPELT.contains(&bare(word).as_str()) {
            right.push(timer(word));
            at += 1;
        } else {
            right.push((*word).to_owned());
            at += 1;
        }
    }
    right.join(" ")
}

/// [`TIMER`], with the punctuation that ended `word`.
fn timer(word: &str) -> String {
    let end = word.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    format!("{TIMER}{}", &word[end..])
}

/// `word` in lower case, without the punctuation around it.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::corrected;

    #[test]
    fn a_misheard_timer_is_written_right() {
        for (heard, right) in [
            (
                "Mets-moi un minute heure, pendant dix",
                "Mets-moi un minuteur, pendant dix",
            ),
            ("Mets un miniteur de", "Mets un minuteur de"),
            ("Arrête le minute heures.", "Arrête le minuteur."),
            (
                "Un minute heure de dix minutes",
                "Un minuteur de dix minutes",
            ),
            ("Miniteur, dix minutes", "minuteur, dix minutes"),
        ] {
            assert_eq!(corrected(heard.to_owned()), right);
        }
    }

    #[test]
    fn what_may_be_french_stays() {
        for heard in [
            "",
            "Dans une minute",
            "Une minute, heure de Paris",
            "Dix minutes heure par heure",
            "Un minute",
            "Un minute, heure de Paris",
            "Mets un minuteur de dix minutes",
        ] {
            assert_eq!(corrected(heard.to_owned()), heard);
        }
    }
}
