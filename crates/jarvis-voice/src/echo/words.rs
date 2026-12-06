//! Words of a text as the echo filter compares them: case, accents and
//! punctuation left out.
//!
//! The text goes through the Unicode canonical caseless match (`caseless`
//! for the case folding, `unicode-normalization` for NFD), then loses its
//! combining marks, so « Été », « été » and « ete » are one word, whether an
//! accent is composed or not. Words are cut at every character that is not a
//! letter or a digit (`char::is_alphanumeric`, the Unicode `Alphabetic` and
//! `Numeric` properties): an apostrophe or a hyphen cuts too, so « l'heure »
//! written with a straight or a curly apostrophe gives the same « l heure ».
//! UAX #29 word boundaries would keep « l'heure » whole and tell the two
//! apostrophes apart.

use caseless::Caseless;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The words of `text`, case folded, without accents, in order.
pub(crate) fn words(text: &str) -> Vec<String> {
    let folded: String = text
        .nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn case_accents_and_punctuation_are_left_out() {
        assert_eq!(words("Été, ÇA va ?!"), ["ete", "ca", "va"]);
    }

    #[test]
    fn a_decomposed_accent_is_the_composed_one() {
        // « é » as « e » followed by U+0301, as macOS may write it.
        assert_eq!(words("e\u{301}te\u{301}"), words("été"));
    }

    #[test]
    fn both_apostrophes_cut_a_word() {
        assert_eq!(words("l'heure"), ["l", "heure"]);
        assert_eq!(words("l\u{2019}heure"), ["l", "heure"]);
    }

    #[test]
    fn digits_stay_and_a_text_without_letters_has_no_word() {
        assert_eq!(words("10 h 12"), ["10", "h", "12"]);
        assert!(words(" … ?! ").is_empty());
    }

    #[test]
    fn case_folding_goes_past_lowercase() {
        // Full case folding: « ß » is « ss ».
        assert_eq!(words("STRASSE straße"), ["strasse", "strasse"]);
    }
}
