//! The words of a transcript as they are compared: the one cut and fold the
//! direct commands of `jarvis-core` and the wake, the stop and the short
//! answers of `jarvis-voice` read, so both hear « oui », « non », « stop » and
//! the name alike.

use std::ops::Range;

use caseless::Caseless;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// What an apostrophe inside a word does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Apostrophes {
    /// « c'est » is one word, any apostrophe written `'`.
    JoinWords,
    /// « c'est » is two words. U+02BC, a letter to Unicode, stays in its word.
    CutWords,
}

/// A word of a transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenWord {
    /// Its bytes in the text, apostrophes around a joined word included.
    pub span: Range<usize>,
    /// The word case folded and without accents.
    pub key: String,
}

/// The words of `text`: runs of letters and digits, combining marks included,
/// hyphens, spaces and punctuation between them, each folded (« arrete » is
/// « arrête »: a transcript may drop accents).
///
/// The folding is the Unicode canonical caseless match (`caseless` for the
/// case, `unicode-normalization` for NFD), then without combining marks.
///
/// # Example
///
/// ```
/// use jarvis_protocol::spoken_words::{Apostrophes, spoken_words};
///
/// let keys: Vec<String> = spoken_words("C’est Arrêté.", Apostrophes::JoinWords)
///     .into_iter()
///     .map(|word| word.key)
///     .collect();
/// assert_eq!(keys, ["c'est", "arrete"]);
/// ```
#[must_use]
pub fn spoken_words(text: &str, apostrophes: Apostrophes) -> Vec<SpokenWord> {
    let joins = apostrophes == Apostrophes::JoinWords;
    let in_word =
        |c: char| c.is_alphanumeric() || is_combining_mark(c) || (joins && is_apostrophe(c));
    let mut words = Vec::new();
    let mut start = None;
    let ends = text.char_indices().map(Some).chain([None]);
    for item in ends {
        match (item, item.is_some_and(|(_, c)| in_word(c)), start) {
            (Some((i, _)), true, None) => start = Some(i),
            (_, false, Some(first)) => {
                let span = first..item.map_or(text.len(), |(i, _)| i);
                let mut key = fold(&text[span.clone()]);
                if joins {
                    key = key.trim_matches(is_apostrophe).replace(is_apostrophe, "'");
                }
                if !key.is_empty() {
                    words.push(SpokenWord { span, key });
                }
                start = None;
            }
            _ => {}
        }
    }
    words
}

/// `text` case folded and without accents.
fn fold(text: &str) -> String {
    text.nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// The apostrophes a transcript may write: straight, typographic (U+2019),
/// opening quote (U+2018) and modifier letter (U+02BC).
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '\u{2bc}')
}

#[cfg(test)]
mod tests {
    use super::{Apostrophes, spoken_words};

    fn keys(text: &str, apostrophes: Apostrophes) -> Vec<String> {
        spoken_words(text, apostrophes)
            .into_iter()
            .map(|word| word.key)
            .collect()
    }

    #[test]
    fn case_accents_and_punctuation_do_not_count() {
        for apostrophes in [Apostrophes::JoinWords, Apostrophes::CutWords] {
            let said = keys("« ARRÊTE-toi », Arre\u{302}te ! 12", apostrophes);
            assert_eq!(said, ["arrete", "toi", "arrete", "12"]);
            assert_eq!(keys(" … \u{301} ", apostrophes), [""; 0]);
        }
    }

    #[test]
    fn an_apostrophe_joins_or_cuts() {
        let text = "'C’est' l\u{2bc}heure";
        assert_eq!(keys(text, Apostrophes::JoinWords), ["c'est", "l'heure"]);
        assert_eq!(
            keys(text, Apostrophes::CutWords),
            ["c", "est", "l\u{2bc}heure"]
        );
    }

    #[test]
    fn a_word_keeps_its_place_in_the_text() {
        let text = "été, J'arvis";
        let spans: Vec<&str> = spoken_words(text, Apostrophes::CutWords)
            .into_iter()
            .map(|word| &text[word.span])
            .collect();
        assert_eq!(spans, ["été", "J", "arvis"]);
    }
}
