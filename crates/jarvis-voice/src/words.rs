//! Words of a text as speech recognition writes them: lower case, no
//! punctuation, apostrophes and hyphens as separators, numbers spelled out
//! in the language of the text.
//!
//! The speech recognition bench (`jarvis-bench`) scores transcripts
//! on these words, and the echo filter compares Jarvis's text with what the
//! recognizer heard of it (with accents left out too). The numbers
//! are spelled by [`num2words`]; each language's separators and spelling sit
//! in its own module (`fr.rs`, `en.rs`), the tokenization is shared.

mod digit;
mod en;
mod fr;
mod number;
mod token;

use caseless::Caseless;
use jarvis_protocol::Lang;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use self::digit::digits_at as count_digits;
use self::number::{decimal_words as number_decimal_words, integer_words, percent_word};
use self::token::{Token, split_words, tokenize};

/// `text` case folded and without accents: the Unicode canonical caseless
/// match (`caseless` for the case folding, `unicode-normalization` for
/// NFD), then without its combining marks. The echo filter and the
/// look for Jarvis's name compare words folded this way.
pub(crate) fn fold(text: &str) -> String {
    text.nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// Normalizes `text` into words: lower case, no punctuation, apostrophes and
/// hyphens as separators, numbers spelled out in `lang`.
///
/// « Jarvis, mets 3 minutes. » and « jarvis mets trois minutes » give the
/// same words, so formatting is never counted as a recognition error.
#[must_use]
pub fn normalize_words(text: &str, lang: Lang) -> Vec<String> {
    let mut words = Vec::new();
    for token in tokenize(text, lang) {
        match token {
            Token::Word(word) => words.push(word),
            Token::Number { int, frac } => {
                let spelled = match frac {
                    None => integer_words(&int, lang),
                    Some(frac) => number_decimal_words(&int, &frac, lang),
                };
                words.extend(split_words(&spelled));
            }
            Token::Percent => words.extend(split_words(percent_word(lang))),
        }
    }
    words
}

/// Number of ASCII digits from `chars[from]`.
pub(crate) fn digits_at(chars: &[char], from: usize) -> usize {
    count_digits(chars, from)
}

/// Reads a number from `chars[i]` in `lang`'s separators. Returns the digits
/// of the integer part, those of the decimal part if any, and the index past
/// the number.
pub(crate) fn read_number(chars: &[char], i: usize, lang: Lang) -> (String, Option<String>, usize) {
    self::number::read_number(chars, i, lang)
}

/// A decimal spelled out in `lang`: « 3,05 » is « trois virgule zéro cinq »
/// in French, « 3.05 » is « three point zero five » in English.
pub(crate) fn decimal_words(int: &str, frac: &str, lang: Lang) -> String {
    number_decimal_words(int, frac, lang)
}

#[cfg(test)]
mod tests {
    use super::{Lang, normalize_words};

    fn norm(text: &str, lang: Lang) -> String {
        normalize_words(text, lang).join(" ")
    }

    #[test]
    fn case_punctuation_apostrophes_and_hyphens() {
        assert_eq!(
            norm("Jarvis, qu'est-ce que tu en penses ?", Lang::Fr),
            "jarvis qu est ce que tu en penses"
        );
        assert_eq!(norm("What's the time?", Lang::En), "what s the time");
        assert_eq!(
            norm("« Éteins » la LUMIÈRE…", Lang::Fr),
            "éteins la lumière"
        );
    }

    #[test]
    fn french_numbers() {
        assert_eq!(norm("21", Lang::Fr), "vingt et un");
        assert_eq!(norm("80", Lang::Fr), "quatre vingts");
        assert_eq!(norm("71", Lang::Fr), "soixante et onze");
        assert_eq!(norm("2026", Lang::Fr), "deux mille vingt six");
        assert_eq!(norm("10\u{202f}000", Lang::Fr), "dix mille");
        assert_eq!(norm("1.000", Lang::Fr), "mille");
        assert_eq!(norm("3,05", Lang::Fr), "trois virgule zéro cinq");
        assert_eq!(norm("12,5 %", Lang::Fr), "douze virgule cinq pour cent");
        assert_eq!(norm("1,500 kg", Lang::Fr), "un virgule cinq cents kg");
    }

    #[test]
    fn english_numbers() {
        assert_eq!(norm("2026", Lang::En), "two thousand twenty six");
        assert_eq!(norm("1,000", Lang::En), "one thousand");
        assert_eq!(norm("3.05", Lang::En), "three point zero five");
        assert_eq!(norm("40%", Lang::En), "forty percent");
        assert_eq!(norm("3.000", Lang::En), "three point zero zero zero");
        assert_eq!(
            norm("1,250.5", Lang::En),
            "one thousand two hundred fifty point five"
        );
    }

    #[test]
    fn numbers_inside_text() {
        assert_eq!(
            norm("Mets un minuteur de 3 minutes.", Lang::Fr),
            "mets un minuteur de trois minutes"
        );
        assert_eq!(norm("le 2e étage", Lang::Fr), "le deux e étage");
    }

    #[test]
    fn a_number_too_large_to_spell_stays_in_digits() {
        let digits = "9".repeat(21);
        assert_eq!(normalize_words(&digits, Lang::Fr), [digits]);
        // u64::MAX, the largest spelled, exactly.
        let spelled = normalize_words(&u64::MAX.to_string(), Lang::En).join(" ");
        assert!(spelled.starts_with("eighteen quintillion"), "{spelled}");
        assert!(spelled.ends_with("six hundred fifteen"), "{spelled}");
    }

    #[test]
    fn a_group_of_two_digits_is_not_thousands() {
        // « 10 00 » with a narrow no-break space is two numbers, not a
        // thousand: « dix » and « zéro ».
        assert_eq!(norm("10\u{202f}00", Lang::Fr), "dix zéro");
    }

    #[test]
    fn a_french_thousands_group_needs_a_first_group_of_three_digits() {
        // « 1234.567 » is a whole number, then another one.
        assert_eq!(
            norm("1234.567", Lang::Fr),
            "mille deux cent trente quatre cinq cent soixante sept"
        );
    }

    #[test]
    fn several_thousands_groups_are_one_number() {
        assert_eq!(
            norm("1.234.567", Lang::Fr),
            "un million deux cent trente quatre mille cinq cent soixante sept"
        );
    }

    #[test]
    fn a_leading_zero_of_a_decimal_is_spelled() {
        assert_eq!(norm("3,005", Lang::Fr), "trois virgule zéro zéro cinq");
    }

    #[test]
    fn letters_and_digits_inside_one_token_are_split() {
        assert_eq!(norm("COVID19", Lang::Fr), "covid dix neuf");
    }
}
