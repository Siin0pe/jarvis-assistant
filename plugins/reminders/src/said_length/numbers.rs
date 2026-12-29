//! The numbers written with a typing mistake: « quarente cinq », « vint ».
//! Unread, « quarente cinq minutes » would be five minutes.

use strsim::osa_distance;

use super::unit::Unit;

/// The numbers said as words, but for those too short to be told from others.
const NUMBERS: &[&str] = &[
    "deux",
    "trois",
    "quatre",
    "cinq",
    "sept",
    "huit",
    "neuf",
    "onze",
    "douze",
    "treize",
    "quatorze",
    "quinze",
    "seize",
    "vingt",
    "trente",
    "quarante",
    "cinquante",
    "soixante",
    "three",
    "four",
    "five",
    "seven",
    "eight",
    "nine",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
];

/// The numbers another one may follow: « quarante cinq », « quatre-vingt ».
const FOLLOWED: &[&str] = &[
    "dix",
    "quatre",
    "vingt",
    "trente",
    "quarante",
    "cinquante",
    "soixante",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
];

/// Names that look like a mistyped number.
const NAMES: &[&str] = &["vin", "vins", "tente", "tentes"];

/// Words before a name, which no number is: « le vin », « la tente ».
const BEFORE_NAMES: &[&str] = &[
    "le", "la", "les", "l", "du", "des", "un", "une", "mon", "ma", "mes", "au", "the", "my",
];

/// The other numbers.
const OTHERS: &[&str] = &[
    "un", "une", "dix", "six", "cent", "cents", "vingts", "one", "two", "ten", "hundred",
];

/// Mistakes in the numbers too short to be compared.
const MISTAKES: &[(&str, &str)] = &[
    ("diz", "dix"),
    ("dis", "dix"),
    ("vin", "vingt"),
    ("cink", "cinq"),
    ("cinque", "cinq"),
    ("katre", "quatre"),
    ("catre", "quatre"),
    ("karante", "quarante"),
    ("carante", "quarante"),
];

/// `text`, in lowercase, with its mistyped numbers right. A word is one only
/// just before a number or a unit: « dis cinq », and not « dis-moi ».
pub(super) fn corrected(text: &str) -> String {
    let mut runs: Vec<String> = Vec::new();
    let mut alphabetic = None;
    for letter in text.chars() {
        match runs.last_mut() {
            Some(run) if alphabetic == Some(letter.is_alphabetic()) => run.push(letter),
            _ => runs.push(letter.to_string()),
        }
        alphabetic = Some(letter.is_alphabetic());
    }
    // From the end: « vint cinc » needs « cinq » first.
    for at in (0..runs.len()).rev() {
        if let Some(number) = mistyped(&runs[at])
            && counts(number, &runs[at + 1..])
            && !(NAMES.contains(&runs[at].as_str())
                && at
                    .checked_sub(2)
                    .is_some_and(|before| BEFORE_NAMES.contains(&runs[before].as_str())))
        {
            number.clone_into(&mut runs[at]);
        }
    }
    runs.concat()
}

/// Whether the runs after `number` start with a unit, or with another number
/// that may follow it.
fn counts(number: &str, after: &[String]) -> bool {
    let [between, rest @ ..] = after else {
        return false;
    };
    let followed = FOLLOWED.contains(&number);
    let apart = between.trim_start_matches([' ', '-']);
    if !apart.is_empty() {
        return followed && apart.starts_with(|first: char| first.is_ascii_digit());
    }
    // « Vint et une »
    if followed && matches!(rest, [et, _, one, ..] if et == "et" && one.starts_with("un")) {
        return true;
    }
    rest.first().is_some_and(|word| {
        followed && is_right(word) || word.len() > 1 && Unit::of(word).is_some()
    })
}

/// Whether `word` is a number written right.
fn is_right(word: &str) -> bool {
    NUMBERS.contains(&word) || OTHERS.contains(&word)
}

/// The number `word` is with one mistake.
fn mistyped(word: &str) -> Option<&'static str> {
    if is_right(word) || Unit::of(word).is_some() {
        return None;
    }
    if let Some((_, number)) = MISTAKES.iter().find(|(mistake, _)| *mistake == word) {
        return Some(number);
    }
    (word.chars().count() >= 4).then(|| near(word, 1)).flatten()
}

/// Whether `word` may be a number nobody can tell: « quarrente ».
pub(super) fn resembles_a_number(word: &str) -> bool {
    !is_right(word) && word.chars().count() >= 7 && near(word, 2).is_some()
}

/// The number at most `mistakes` away from `word`, with its first letter.
fn near(word: &str, mistakes: usize) -> Option<&'static str> {
    NUMBERS
        .iter()
        .copied()
        .filter(|number| number.chars().next() == word.chars().next())
        .find(|number| osa_distance(number, word) <= mistakes)
}

#[cfg(test)]
mod tests {
    use super::{corrected, resembles_a_number};

    #[test]
    fn a_mistyped_number_is_corrected_only_where_it_counts() {
        for (text, right) in [
            ("quarente cinq minutes", "quarante cinq minutes"),
            ("dis sept minutes", "dix sept minutes"),
            ("quatre-vint-dis minutes", "quatre-vingt-dix minutes"),
            ("vint 5 minutes", "vingt 5 minutes"),
            ("twenti five minutes", "twenty five minutes"),
            ("dis-moi, dans cinc minuttes", "dis-moi, dans cinq minuttes"),
            ("la tente et le four", "la tente et le four"),
            ("pour le vin cinq minutes", "pour le vin cinq minutes"),
            ("un vint cinq minutes", "un vingt cinq minutes"),
            ("vint et une minutes", "vingt et une minutes"),
            ("eau douce cinq minutes", "eau douce cinq minutes"),
        ] {
            assert_eq!(corrected(text), right);
        }
        assert!(resembles_a_number("quarrente"));
        for word in ["minuteur", "quiche", "quinoa", "douche", "truite"] {
            assert!(!resembles_a_number(word), "{word}");
        }
    }
}
