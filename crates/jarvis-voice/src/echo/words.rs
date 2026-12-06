//! Words of a text as the echo filter compares them: those of
//! [`normalize_words`] (numbers spelled out, punctuation left out), with
//! case and accents left out too.
//!
//! The text goes through the Unicode canonical caseless match (`caseless`
//! for the case folding, `unicode-normalization` for NFD), then loses its
//! combining marks, so « Été », « été » and « ete » are one word, whether an
//! accent is composed or not. It is folded before it is cut into words, so a
//! combining mark never cuts a word, and each word again after, as spelled
//! numbers carry accents (« zéro »).

use caseless::Caseless;
use jarvis_protocol::Lang;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::words::normalize_words;

/// The words of `text`, written in `lang`, case folded, without accents,
/// numbers spelled out, in order.
pub(crate) fn words(text: &str, lang: Lang) -> Vec<String> {
    normalize_words(&fold(text), lang)
        .iter()
        .map(|word| fold(word))
        .collect()
}

/// `text` case folded and without accents.
fn fold(text: &str) -> String {
    text.nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Lang;

    use super::words;

    #[test]
    fn case_accents_and_punctuation_are_left_out() {
        assert_eq!(words("Été, ÇA va ?!", Lang::Fr), ["ete", "ca", "va"]);
    }

    #[test]
    fn a_decomposed_accent_is_the_composed_one() {
        // « é » as « e » followed by U+0301, as macOS may write it.
        assert_eq!(words("e\u{301}te\u{301}", Lang::Fr), ["ete"]);
    }

    #[test]
    fn both_apostrophes_cut_a_word() {
        assert_eq!(words("l'heure", Lang::Fr), ["l", "heure"]);
        assert_eq!(words("l\u{2019}heure", Lang::Fr), ["l", "heure"]);
    }

    #[test]
    fn spelled_numbers_lose_their_accents() {
        assert_eq!(words("10 h 18", Lang::Fr), ["dix", "h", "dix", "huit"]);
        assert_eq!(
            words("3,05", Lang::Fr),
            ["trois", "virgule", "zero", "cinq"]
        );
    }

    #[test]
    fn case_folding_goes_past_lowercase() {
        // Full case folding: « ß » is « ss ».
        assert_eq!(words("STRASSE straße", Lang::En), ["strasse", "strasse"]);
    }
}
