//! Words of a text as the echo filter compares them: case, accents and
//! punctuation left out, numbers spelled out.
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
//!
//! A word of digits is spelled out in the text's language by `num2words`, as
//! the bench's normalization does (`jarvis-bench`, JAR-85): the model may
//! write « 10 h 12 » for the voice, the recognizer « dix heures douze ».

use caseless::Caseless;
use jarvis_protocol::Lang;
use num2words::Num2Words;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The words of `text`, written in `lang`, case folded, without accents,
/// numbers spelled out, in order.
pub(crate) fn words(text: &str, lang: Lang) -> Vec<String> {
    let mut words = Vec::new();
    for word in folded_words(text) {
        match spelled(&word, lang) {
            Some(spelled) => words.extend(folded_words(&spelled)),
            None => words.push(word),
        }
    }
    words
}

/// The words of `text`, case folded and without accents.
fn folded_words(text: &str) -> Vec<String> {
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

/// A word of ASCII digits spelled out in `lang`, when it fits a `u64`:
/// `num2words` 1.2 holds about 40 significant digits and spells a longer
/// number rounded, with no error.
fn spelled(word: &str, lang: Lang) -> Option<String> {
    if !word.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number = word.parse::<u64>().ok()?;
    let spelled = Num2Words::new(number)
        .lang(match lang {
            Lang::Fr => num2words::Lang::French,
            Lang::En => num2words::Lang::English,
        })
        .cardinal()
        .to_words()
        .ok()?;
    Some(match lang {
        // num2words writes the British « two thousand and six »; the
        // recognizers write the American form, without « and ».
        Lang::En => spelled
            .split(' ')
            .filter(|word| *word != "and")
            .collect::<Vec<_>>()
            .join(" "),
        Lang::Fr => spelled,
    })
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
        assert_eq!(words("e\u{301}te\u{301}", Lang::Fr), words("été", Lang::Fr));
    }

    #[test]
    fn both_apostrophes_cut_a_word() {
        assert_eq!(words("l'heure", Lang::Fr), ["l", "heure"]);
        assert_eq!(words("l\u{2019}heure", Lang::Fr), ["l", "heure"]);
    }

    #[test]
    fn numbers_are_spelled_in_the_language() {
        assert_eq!(words("10 h 18", Lang::Fr), ["dix", "h", "dix", "huit"]);
        assert_eq!(words("2006", Lang::En), ["two", "thousand", "six"]);
        assert_eq!(words("1er", Lang::Fr), ["1er"]);
    }

    #[test]
    fn a_text_without_letters_has_no_word() {
        assert!(words(" … ?! ", Lang::Fr).is_empty());
    }

    #[test]
    fn case_folding_goes_past_lowercase() {
        // Full case folding: « ß » is « ss ».
        assert_eq!(words("STRASSE straße", Lang::En), ["strasse", "strasse"]);
    }
}
