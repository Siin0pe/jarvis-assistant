//! A sentence made of comparable words, its numbers in digits.

use text2num::{Language, replace_numbers_in_text};

use super::numbers::corrected;
use super::unit::{Unit, digits};
use super::vocabulary::{TIMERS, is_a_number};

/// Phrases read as one word, or as the words after them.
const PHRASES: &[(&str, &str)] = &[
    ("compte à rebours", "minuteur"),
    ("compte a rebours", "minuteur"),
    ("à peu près", "environ"),
    ("a peu pres", "environ"),
    ("au bout de", "dans"),
    ("quatrevin", "quatre-vin"),
    ("dixsept", "dix-sept"),
    ("dixhuit", "dix-huit"),
    ("dixneuf", "dix-neuf"),
    ("demiheure", "demi-heure"),
    ("dheure", "d'heure"),
    ("cart d'", "quart d'"),
    ("quar d'", "quart d'"),
    ("merci d'avance", "merci"),
    ("-quart", " quart"),
    (" or so", ""),
    ("°c", " degrés"),
    ("°f", " degrés"),
    ("°", " degrés"),
    ("''", " sec "),
    ("p'tit", "petit"),
    // Its « s » is no second.
    ("s'il", "stp"),
    (" s il ", " stp "),
];

/// The fewest minutes said after an hour without their unit: « une heure, dix »,
/// and not « une heure, deux maximum ».
const FIRST_MINUTES: u64 = 10;

/// Fractions in signs. A half after a number goes on with it: « 1½ ».
const FRACTIONS: &[(&str, &str)] = &[
    ("1/2", "demi"),
    ("½", "demi"),
    ("1/4", "1 quart"),
    ("¼", "1 quart"),
    ("3/4", "3 quarts"),
    ("¾", "3 quarts"),
];

/// Units of heat or power: « à 180 degrés » says nothing of a length.
const SETTINGS: &[&str] = &["degré", "degrés", "degre", "degres", "degrees", "watts"];

/// Words that say how a length feels and not how long it is: « 2 petites
/// minutes », « une bonne heure », "ten short minutes".
const FEELINGS: &[&str] = &[
    "petit",
    "prochaine",
    "prochaines",
    "next",
    "long",
    "longue",
    "longs",
    "longues",
    "grande",
    "grandes",
    "ptit",
    "ptite",
    "ptits",
    "ptites",
    "petite",
    "petits",
    "petites",
    "bon",
    "bonne",
    "bons",
    "bonnes",
    "gros",
    "grosse",
    "grosses",
    "little",
    "good",
    "short",
    "quick",
    "full",
    "whole",
];

/// The words of `text`, in lowercase, its numbers in digits and without what
/// says nothing of a length.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut text = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'");
    for (phrase, word) in PHRASES {
        text = text.replace(phrase, word);
    }
    text = in_one_language(&corrected(&fractions_in_words(&with_minutes(&text))));
    for language in [Language::french(), Language::english()] {
        text = replace_numbers_in_text(&text, &language, 0.0);
    }
    let mut words: Vec<String> = Vec::new();
    // Whether « 20aine » was just read, and its « de » comes.
    let mut about = false;
    for word in without_commas(split(&text)) {
        match word.as_str() {
            // « Toutes petites », and not « toutes les dix minutes ».
            feeling if FEELINGS.contains(&feeling) => {
                words.pop_if(|last| ["tout", "toute", "toutes"].contains(&last.as_str()));
            }
            "aine" | "taine" if words.last().is_some_and(|last| digits(last).is_some()) => {
                let number = words.pop();
                words.pop_if(|last| last == "1" || last == "une");
                words.extend(number);
                about = true;
            }
            // « Un 2e minuteur »
            "e" | "er" | "ère" | "ème" | "eme" | "nd" | "st" | "rd" | "th"
                if words.last().is_some_and(|last| digits(last).is_some()) =>
            {
                words.pop();
            }
            "de" if about => about = false,
            setting
                if SETTINGS.contains(&setting)
                    && words.last().is_some_and(|last| is_a_number(last)) =>
            {
                words.pop();
                words.pop_if(|last| last == "à" || last == "at");
            }
            // text2num leaves « neuf » alone where it may mean « new ».
            "neuf" => words.push("9".to_owned()),
            _ => {
                // « A good ten minutes », and « à » without its accent: « mets-le
                // a dix minutes », « de cinq a dix minutes ».
                if digits(&word).is_some() && words.pop_if(|last| last == "a").is_some() {
                    let reached = words.last().is_some_and(|last| {
                        ["le", "la", "les", "minuteur"].contains(&last.as_str())
                            || is_a_number(last)
                            || Unit::of(last).is_some()
                    });
                    if reached {
                        words.push("à".to_owned());
                    }
                }
                words.push(word);
            }
        }
    }
    words
}

/// `words` without their commas, but for the one between two lengths: « à
/// 15 h, 30 minutes avant », « 5 minutes, 10 max ».
fn without_commas(words: Vec<String>) -> Vec<String> {
    let unit = |at: usize| words.get(at).and_then(|word| Unit::of(word));
    let parts = |at: usize| {
        let Some(first) = at.checked_sub(1).and_then(unit) else {
            return false;
        };
        let Some(next) = words.get(at + 1).and_then(|word| digits(word)) else {
            return false;
        };
        if unit(at + 2).is_some() {
            return words
                .get(at + 3)
                .is_some_and(|word| ["avant", "before"].contains(&word.as_str()));
        }
        // « Une heure, trente » is one length.
        first != Unit::Hour || next < FIRST_MINUTES
    };
    let kept: Vec<bool> = (0..words.len())
        .map(|at| words[at] != "," || parts(at))
        .collect();
    words
        .into_iter()
        .zip(kept)
        .filter_map(|(word, kept)| kept.then_some(word))
        .collect()
}

/// `text` with the sign of its minutes in words: « 2'30 ».
fn with_minutes(text: &str) -> String {
    let mut written = String::new();
    for letter in text.chars() {
        let counted = written.ends_with(|last: char| last.is_ascii_digit());
        if letter == '\'' && counted {
            written.push_str(" min ");
        } else {
            written.push(letter);
        }
    }
    written
}

/// `text` with its [`FRACTIONS`] in words, but for those of a date (« 21/2 »).
fn fractions_in_words(text: &str) -> String {
    let digit = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_digit());
    let mut written = String::new();
    let mut rest = text;
    while let Some((at, sign, word)) = FRACTIONS
        .iter()
        .filter_map(|(sign, word)| Some((rest.find(sign)?, *sign, *word)))
        .min_by_key(|(at, ..)| *at)
    {
        written.push_str(&rest[..at]);
        rest = &rest[at + sign.len()..];
        let dated = sign.contains('/')
            && (digit(written.chars().next_back()) || digit(rest.chars().next()));
        if dated {
            written.push_str(sign);
        } else if word == "demi" && digit(written.trim_end().chars().next_back()) {
            written.truncate(written.trim_end().len());
            written.push_str(",5 ");
        } else {
            written.extend([" ", word, " "]);
        }
    }
    written.push_str(rest);
    written
}

/// `text` without the words that `text2num` takes for a number of the other
/// language: "one second" is no "2nd", and « le four » is an oven.
fn in_one_language(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').collect();
    let bare = |at: usize| {
        words
            .get(at)
            .map(|word| word.trim_matches(['.', ',', '?', '!']))
    };
    let is = |at: Option<usize>, names: &[&str]| {
        at.and_then(bare).is_some_and(|word| names.contains(&word))
    };
    let digit = |at: usize| {
        words
            .get(at)
            .is_some_and(|word| word.starts_with(|first: char| first.is_ascii_digit()))
    };
    let mut kept = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let next = Some(at + 1);
        match bare(at) {
            // « Un second minuteur »
            Some("second" | "seconde")
                if (is(next, TIMERS) || digit(at + 1))
                    && is(at.checked_sub(1), &["un", "une", "a", "le", "the"]) => {}
            // « Mets-moi un 10 minutes », and not « une heure et un 15 minutes »
            Some("un" | "une")
                if !word.ends_with(',') && digit(at + 1) && !is(at.checked_sub(1), &["et"]) => {}
            Some("second") => kept.push("sec"),
            Some("four")
                if !is(next, &["and", "or", "to", "five", "hundred"])
                    && bare(at + 1).is_none_or(|next| Unit::of(next).is_none()) =>
            {
                kept.push("oven");
            }
            _ => kept.push(word),
        }
    }
    kept.join(" ")
}

/// Whether `text` says how hours feel: « une petite heure ».
pub(super) fn holds_a_feeling(text: &str) -> bool {
    split(&text.to_lowercase())
        .windows(2)
        .any(|pair| FEELINGS.contains(&pair[0].as_str()) && Unit::of(&pair[1]) == Some(Unit::Hour))
}

/// The words of `text`; a number stands apart from the unit written against
/// it, a decimal number stays whole, and « 1h30 » says its minutes.
fn split(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    // How many words are written against one another, up to the last one.
    let mut against = 1;
    let mut last = ' ';
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let decimal = matches!(letter, '.' | ',')
            && last.is_ascii_digit()
            && letters.peek().is_some_and(char::is_ascii_digit);
        if !letter.is_alphanumeric() && !decimal {
            if letter == ',' && !words.is_empty() {
                words.push(",".to_owned());
            }
            last = ' ';
            continue;
        }
        let same = decimal
            || matches!(last, '.' | ',')
            || last.is_alphanumeric() && last.is_ascii_digit() == letter.is_ascii_digit();
        match words.last_mut() {
            Some(word) if same => word.push(letter),
            _ => {
                against = if last == ' ' { 1 } else { against + 1 };
                words.push(letter.to_string());
            }
        }
        last = letter;
        let ends = !letters.peek().is_some_and(|next| next.is_alphanumeric());
        if ends && against == 3 && letter.is_ascii_digit() {
            let unit = words.iter().rev().nth(1).and_then(|unit| Unit::of(unit));
            words.extend(match unit {
                Some(Unit::Hour) => Some("min".to_owned()),
                Some(Unit::Minute) => Some("sec".to_owned()),
                Some(Unit::Second) | None => None,
            });
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn a_date_is_no_fraction() {
        assert_eq!(words("le 21/2"), ["le", "21", "2"]);
        assert_eq!(words("1/2 heure"), ["demi", "heure"]);
    }

    #[test]
    fn an_oven_is_no_number() {
        assert_eq!(
            words("au four, 10 minutes"),
            ["au", "oven", "10", "minutes"]
        );
        assert_eq!(words("four minutes"), ["4", "minutes"]);
        assert_eq!(words("twenty-four minutes"), ["24", "minutes"]);
    }
}
