//! Words of a text as speech recognition writes them: lower case, no
//! punctuation, apostrophes and hyphens as separators, numbers spelled out
//! in French or English.
//!
//! The speech recognition bench (`jarvis-bench`) scores transcripts
//! on these words, and the echo filter compares Jarvis's text with what the
//! recognizer heard of it (with accents left out too). The numbers
//! are spelled by [`num2words`]; only the tokenization of digit groups is
//! ours.

use caseless::Caseless;
use jarvis_protocol::Lang;
use num2words::Num2Words;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// `text` case folded and without accents: the Unicode canonical caseless
/// match (`caseless` for the case folding, `unicode-normalization` for
/// NFD), then without its combining marks. The echo filter and the
/// wake word's call rule compare words folded this way.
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
                    Some(frac) => decimal_words(&int, &frac, lang),
                };
                words.extend(split_words(&spelled));
            }
            Token::Percent => words.extend(split_words(match lang {
                Lang::Fr => "pour cent",
                Lang::En => "percent",
            })),
        }
    }
    words
}

fn split_words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split([' ', '-'])
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
}

#[derive(Debug, PartialEq)]
enum Token {
    Word(String),
    /// Digits of the integer part, and of the decimal part if any.
    Number {
        int: String,
        frac: Option<String>,
    },
    Percent,
}

/// Thin and narrow no-break spaces that group thousands (« 10 000 »).
fn is_group_space(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{202f}' | '\u{2009}')
}

fn tokenize(text: &str, lang: Lang) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let (int, frac, next) = read_number(&chars, i, lang);
            tokens.push(Token::Number { int, frac });
            i = next;
        } else if c.is_alphanumeric() {
            let start = i;
            while i < chars.len() && chars[i].is_alphanumeric() && !chars[i].is_ascii_digit() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            tokens.push(Token::Word(word.to_lowercase()));
        } else {
            if c == '%' {
                tokens.push(Token::Percent);
            }
            i += 1;
        }
    }
    tokens
}

/// Number of ASCII digits from `chars[from]`.
pub(crate) fn digits_at(chars: &[char], from: usize) -> usize {
    chars[from.min(chars.len())..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count()
}

/// Reads a number from `chars[i]`: groups of thousands separated by a
/// no-break space, or by a dot in French and a comma in English, then a
/// decimal part after a comma in French and a dot in English. Returns the
/// digits of the integer part, those of the decimal part if any, and the
/// index past the number.
pub(crate) fn read_number(
    chars: &[char],
    mut i: usize,
    lang: Lang,
) -> (String, Option<String>, usize) {
    let (group, decimal) = match lang {
        Lang::Fr => ('.', ','),
        Lang::En => (',', '.'),
    };
    let n = digits_at(chars, i);
    let mut int: String = chars[i..i + n].iter().collect();
    i += n;
    let mut frac = None;
    while i + 1 < chars.len() {
        let sep = chars[i];
        let n = digits_at(chars, i + 1);
        if n == 0 {
            break;
        }
        if is_group_space(sep) && n == 3 {
            int.extend(&chars[i + 1..i + 4]);
            i += 4;
        } else if sep == group && n == 3 && int.len() <= 3 {
            // « 1.000 » in French, « 1,000 » in English: a group of three
            // digits that ends the number, or is followed by more groups, is
            // thousands.
            let mut k = i;
            let mut groups = String::new();
            while k + 1 < chars.len() && chars[k] == sep && digits_at(chars, k + 1) == 3 {
                groups.extend(&chars[k + 1..k + 4]);
                k += 4;
            }
            if k < chars.len() && chars[k].is_ascii_digit() {
                break;
            }
            int.push_str(&groups);
            i = k;
        } else if sep == decimal {
            frac = Some(chars[i + 1..i + 1 + n].iter().collect());
            i += 1 + n;
            break;
        } else {
            break;
        }
    }
    (int, frac, i)
}

/// An integer spelled out; the digits themselves past `u64`. A `u64` is
/// exact in [`num2words`]' numbers (about 40 significant digits), which
/// spell a longer number rounded, with no error.
fn integer_words(digits: &str, lang: Lang) -> String {
    let spelled = digits.parse::<u64>().ok().map(|n| {
        Num2Words::new(n)
            .lang(match lang {
                Lang::Fr => num2words::Lang::French,
                Lang::En => num2words::Lang::English,
            })
            .cardinal()
            .to_words()
    });
    match spelled {
        Some(Ok(words)) => match lang {
            // num2words writes the British « two thousand and six »; the
            // recognizers write the American form, without « and ».
            Lang::En => words
                .split(' ')
                .filter(|word| *word != "and")
                .collect::<Vec<_>>()
                .join(" "),
            Lang::Fr => words,
        },
        _ => digits.to_owned(),
    }
}

/// A decimal spelled out: « 3,05 » is « trois virgule zéro cinq » in French,
/// « 3.05 » is « three point zero five » in English.
pub(crate) fn decimal_words(int: &str, frac: &str, lang: Lang) -> String {
    let mut spelled = integer_words(int, lang);
    match lang {
        Lang::Fr => {
            spelled.push_str(" virgule");
            let zeros = frac.chars().take_while(|&c| c == '0').count();
            for _ in 0..zeros {
                spelled.push_str(" zéro");
            }
            if zeros < frac.len() {
                spelled.push(' ');
                spelled.push_str(&integer_words(&frac[zeros..], lang));
            }
        }
        Lang::En => {
            spelled.push_str(" point");
            for digit in frac.chars() {
                spelled.push(' ');
                spelled.push_str(&integer_words(&digit.to_string(), lang));
            }
        }
    }
    spelled
}

#[cfg(test)]
mod tests {
    use super::*;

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
