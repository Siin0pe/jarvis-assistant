//! French rules for reading a sentence aloud: thousands by a dot, a decimal
//! comma, dates written « 13/12/2026 », « 14h30 », feminine counts, French
//! ordinals and units.

use num2words::Num2Words;

use super::language::{PHONE_DIGITS, Reading};
use super::pieces::{
    self, NO_SEPARATOR, Number, Piece, gap, listed, mark, number, word, word_before,
};
use super::regnal::REGNAL;
use super::spell::{Gender, spelled};
use super::units::Unit;
use crate::words::{decimal_words, digits_at};

/// Words after which a Roman numeral is a plain number: « chapitre IV ».
pub(super) const NUMBERED: &[&str] = &[
    "chapitre", "tome", "acte", "livre", "partie", "titre", "scène", "annexe", "leçon", "saison",
    "épisode", "niveau", "classe", "chant", "étape", "volume", "section", "article", "phase",
    "type",
];

/// Words before which a Roman numeral is an ordinal: « XX siècle ».
pub(super) const CENTURY: &[&str] = &["siècle", "siècles", "millénaire", "millénaires"];

/// French feminine nouns a number often counts: « une heure », « vingt et
/// une pages ».
const FEMININE: &[&str] = &[
    "heure",
    "heures",
    "minute",
    "minutes",
    "seconde",
    "secondes",
    "fois",
    "semaine",
    "semaines",
    "année",
    "années",
    "personne",
    "personnes",
    "page",
    "pages",
    "étape",
    "étapes",
    "chose",
    "choses",
    "tâche",
    "tâches",
    "fenêtre",
    "fenêtres",
    "ligne",
    "lignes",
    "note",
    "notes",
    "question",
    "questions",
    "nuit",
    "alarme",
    "alarmes",
    "journée",
    "journées",
    "réunion",
    "réunions",
    "réponse",
    "réponses",
    "photo",
    "photos",
    "chanson",
    "chansons",
    "recette",
    "recettes",
    "tasse",
    "tasses",
    "cuillère",
    "cuillères",
];

const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// French ordinals as `num2words` writes them, and as they are read.
const ORDINALS: [(&str, &str); 4] = [
    ("cinqième", "cinquième"),
    ("neufième", "neuvième"),
    ("vingtsième", "vingtième"),
    ("centsième", "centième"),
];

pub(super) static RULES: Reading = Reading {
    separators,
    date,
    time,
    ordinal_word,
    decade: None,
    quantity,
    plain,
    minus: "moins ",
    number_word: "numéro",
    roman_in_context,
};

/// Separators of a French sentence: spaces group thousands and a single dot
/// before one or two digits is a decimal comma.
fn separators(chars: &[char]) -> Vec<char> {
    // A copy: edited while the text as written is still read.
    let mut parsed = chars.to_vec();
    pieces::group_by_spaces(chars, &mut parsed);
    let mut i = 0;
    while i < chars.len() {
        let first = digits_at(chars, i);
        if first == 0 {
            i += 1;
            continue;
        }
        let mut end = i + first;
        let mut dots = Vec::new();
        let mut thousands = first <= 3;
        while chars.get(end) == Some(&'.') {
            let group = digits_at(chars, end + 1);
            if group == 0 {
                break;
            }
            thousands &= group == 3;
            dots.push(end);
            end += 1 + group;
        }
        match dots.as_slice() {
            &[dot] if end - dot <= 3 => parsed[dot] = ',',
            [_, _, ..] if !thousands || pieces::address(&chars[i..end]) => {
                for &dot in &dots {
                    parsed[dot] = NO_SEPARATOR;
                }
            }
            _ => {}
        }
        i = end;
    }
    parsed
}

/// « 13/12/2026 », « 13/12 » and « 13/12/26 » in French, « 2026-12-13 » too.
fn date(p: &[Piece], i: usize) -> Option<(String, usize)> {
    let (first, sep, second) = (number(p, i)?, mark(p, i + 1)?, number(p, i + 2)?);
    let (day, month, year_value, next) = match sep {
        '-' if first.text.len() == 4 && second.text.len() == 2 => {
            if mark(p, i + 3) != Some(sep) {
                return None;
            }
            let last = number(p, i + 4).filter(|last| last.text.len() == 2)?;
            (
                last.plain(2)?,
                second.plain(2)?,
                Some(first.plain(4)?),
                i + 5,
            )
        }
        '/' => {
            let (year_value, next) = if mark(p, i + 3) == Some(sep) {
                let last = number(p, i + 4)?;
                let value = match last.text.len() {
                    4 => last.plain(4)?,
                    2 => 2000 + last.plain(2)?,
                    _ => return None,
                };
                (Some(value), i + 5)
            } else {
                if first.text.len() != 2 || second.text.len() != 2 {
                    return None;
                }
                (None, i + 3)
            };
            (first.plain(2)?, second.plain(2)?, year_value, next)
        }
        _ => return None,
    };
    if !(1..=31).contains(&day) {
        return None;
    }
    let month = usize::try_from(month).ok()?.checked_sub(1)?;
    let mut said = format!("{} {}", day_of_month(day), MONTHS.get(month)?);
    if let Some(value) = year_value {
        said.push(' ');
        said.push_str(&year(value));
    }
    Some((said, next))
}

/// A French day of the month: « premier », then the cardinal.
fn day_of_month(day: u64) -> String {
    if day == 1 {
        "premier".to_owned()
    } else {
        cardinal(day, Gender::Masculine)
    }
}

/// « 14h30 », « 14 h 30 », « 14:30 ».
fn time(p: &[Piece], i: usize) -> Option<(String, usize)> {
    let hours = number(p, i)?.plain(2)?;
    let (minutes, next) = if mark(p, i + 1) == Some(':') {
        let minutes = number(p, i + 2).filter(|m| m.text.len() == 2)?;
        (Some(minutes.plain(2)?), i + 3)
    } else {
        let h = gap(p, i + 1);
        if word(p, h)? != "h" {
            return None;
        }
        let at = gap(p, h + 1);
        let minutes = number(p, at).filter(|m| m.text.len() == 2)?;
        (Some(minutes.plain(2)?), at + 1)
    };
    if hours > 23 || minutes.is_some_and(|m| m > 59) || mark(p, next) == Some(':') {
        return None;
    }
    let minutes = minutes?;
    let mut said = cardinal(hours, Gender::Feminine);
    said.push_str(if hours < 2 { " heure" } else { " heures" });
    if minutes > 0 {
        said.push(' ');
        said.push_str(&cardinal(minutes, Gender::Feminine));
    }
    Some((said, next))
}

/// The ordinal `value` with its written French `suffix`.
fn ordinal_word(value: u64, suffix: &str) -> Option<String> {
    match suffix {
        "er" | "ᵉʳ" if value == 1 => Some("premier".to_owned()),
        "re" | "ère" | "ere" | "ʳᵉ" if value == 1 => Some("première".to_owned()),
        "nd" if value == 2 => Some("second".to_owned()),
        "nde" if value == 2 => Some("seconde".to_owned()),
        "es" | "èmes" | "emes" | "ᵉˢ" => Some(ordinal(value) + "s"),
        "e" | "ème" | "eme" | "ième" | "ieme" | "è" | "ᵉ" | "st" | "nd" | "rd" | "th" => {
            Some(ordinal(value))
        }
        _ => None,
    }
}

/// `n` with its unit: « douze virgule cinq kilomètres ».
fn quantity(n: &Number, unit: Unit) -> String {
    let gender = if feminine_unit(unit) {
        Gender::Feminine
    } else {
        Gender::Masculine
    };
    let int: Option<u64> = n.int.parse().ok();
    if unit.money()
        && let Some(cents) = n.frac.as_deref().filter(|f| f.len() == 2)
    {
        let mut said = format!(
            "{} {}",
            digits(&n.int, gender),
            unit_name(unit, plural(int, None))
        );
        if let Some(cents) = cents.parse::<u64>().ok().filter(|c| *c > 0) {
            said.push(' ');
            said.push_str(&cardinal(cents, Gender::Masculine));
        }
        return said;
    }
    let words = match &n.frac {
        None => digits(&n.int, gender),
        Some(frac) => decimal_words(&n.int, frac, jarvis_protocol::Lang::Fr),
    };
    format!(
        "{words} {}",
        unit_name(unit, plural(int, n.frac.as_deref()))
    )
}

/// A French unit after `int` is plural from 2.
fn plural(int: Option<u64>, _frac: Option<&str>) -> bool {
    int.is_none_or(|v| v >= 2)
}

/// A number alone in French: a phone number by pairs, a feminine count
/// before « heures », else the cardinal or the decimal.
fn plain(p: &[Piece], i: usize, n: &Number) -> String {
    if let Some(frac) = &n.frac {
        return decimal_words(&n.int, frac, jarvis_protocol::Lang::Fr);
    }
    if n.text.len() >= PHONE_DIGITS
        && n.text.bytes().all(|b| b.is_ascii_digit())
        && (n.text.starts_with('0') || after_plus_sign(p, i))
    {
        return pairs(&n.text);
    }
    let feminine = word(p, gap(p, i + 1)).is_some_and(|w| listed(FEMININE, w));
    digits(
        &n.int,
        if feminine {
            Gender::Feminine
        } else {
            Gender::Masculine
        },
    )
}

/// Whether a « + » opens the number at `i`: one written against a number
/// before it is an addition.
fn after_plus_sign(p: &[Piece], i: usize) -> bool {
    i.checked_sub(1).is_some_and(|plus| {
        mark(p, plus) == Some('+')
            && plus
                .checked_sub(1)
                .is_none_or(|before| number(p, before).is_none())
    })
}

/// A Roman numeral in its French context. Only I, V and X make a sovereign's
/// or a century's numeral, so « Washington DC » stays letters; a single one of
/// them follows only a reigning first name (« Charles X », not « Génération
/// X »).
fn roman_in_context(p: &[Piece], i: usize, w: &str) -> Option<String> {
    use super::roman;
    let value = roman::value(w)?;
    let small = w.bytes().all(|b| matches!(b, b'I' | b'V' | b'X'));
    if small && word(p, gap(p, i + 1)).is_some_and(super::century) {
        return Some(ordinal(value));
    }
    let before = word_before(p, i)?;
    if super::numbered(before) && (small || w.len() > 1) {
        return Some(cardinal(value, Gender::Masculine));
    }
    let named = before.chars().count() > 1
        && before.starts_with(char::is_uppercase)
        && before.chars().skip(1).all(char::is_lowercase);
    let lettered = w.len() == 1 && !listed(REGNAL, before);
    if !small || !named || lettered {
        return None;
    }
    Some(if value == 1 {
        "premier".to_owned()
    } else {
        cardinal(value, Gender::Masculine)
    })
}

/// The French name of `unit`, plural or not.
fn unit_name(unit: Unit, plural: bool) -> &'static str {
    let names: [&str; 2] = match unit {
        Unit::Percent => ["pour cent", "pour cent"],
        Unit::Celsius => ["degré Celsius", "degrés Celsius"],
        Unit::Fahrenheit => ["degré Fahrenheit", "degrés Fahrenheit"],
        Unit::Degree => ["degré", "degrés"],
        Unit::Euro => ["euro", "euros"],
        Unit::Dollar => ["dollar", "dollars"],
        Unit::Pound => ["livre", "livres"],
        Unit::Speed => ["kilomètre heure", "kilomètres heure"],
        Unit::MetrePerSecond => ["mètre par seconde", "mètres par seconde"],
        Unit::Kilometre => ["kilomètre", "kilomètres"],
        Unit::SquareKilometre => ["kilomètre carré", "kilomètres carrés"],
        Unit::Metre => ["mètre", "mètres"],
        Unit::SquareMetre => ["mètre carré", "mètres carrés"],
        Unit::CubicMetre => ["mètre cube", "mètres cubes"],
        Unit::Centimetre => ["centimètre", "centimètres"],
        Unit::Millimetre => ["millimètre", "millimètres"],
        Unit::Kilogram => ["kilogramme", "kilogrammes"],
        Unit::Gram => ["gramme", "grammes"],
        Unit::Milligram => ["milligramme", "milligrammes"],
        Unit::Litre => ["litre", "litres"],
        Unit::Millilitre => ["millilitre", "millilitres"],
        Unit::Centilitre => ["centilitre", "centilitres"],
        Unit::Hour => ["heure", "heures"],
        Unit::Minute => ["minute", "minutes"],
        Unit::Second => ["seconde", "secondes"],
        Unit::Millisecond => ["milliseconde", "millisecondes"],
        Unit::Terabyte => ["téraoctet", "téraoctets"],
        Unit::Gigabyte => ["gigaoctet", "gigaoctets"],
        Unit::Megabyte => ["mégaoctet", "mégaoctets"],
        Unit::Kilobyte => ["kilooctet", "kilooctets"],
        Unit::Gigahertz => ["gigahertz", "gigahertz"],
        Unit::Megahertz => ["mégahertz", "mégahertz"],
        Unit::Kilohertz => ["kilohertz", "kilohertz"],
        Unit::Hertz => ["hertz", "hertz"],
        Unit::KilowattHour => ["kilowattheure", "kilowattheures"],
        Unit::Kilowatt => ["kilowatt", "kilowatts"],
        Unit::Watt => ["watt", "watts"],
        Unit::Volt => ["volt", "volts"],
    };
    names[usize::from(plural)]
}

/// Whether `unit` is a feminine French noun.
const fn feminine_unit(unit: Unit) -> bool {
    matches!(
        unit,
        Unit::Hour | Unit::Minute | Unit::Second | Unit::Millisecond | Unit::Pound
    )
}

/// `n` in words, built by `build` from a `num2words` builder.
fn words(n: u64, build: impl FnOnce(Num2Words) -> Num2Words) -> String {
    spelled(n, num2words::Lang::French, build).unwrap_or_else(|| n.to_string())
}

/// `n` as a cardinal: « vingt et une » before a feminine noun.
fn cardinal(n: u64, gender: Gender) -> String {
    words(n, |number| match gender {
        Gender::Feminine => number.prefer("feminine"),
        Gender::Masculine => number,
    })
}

/// `n` as an ordinal: « dix-neuvième ».
fn ordinal(n: u64) -> String {
    let spelled = words(n, Num2Words::ordinal);
    for (written, read) in ORDINALS {
        if let Some(stem) = spelled.strip_suffix(written) {
            return format!("{stem}{read}");
        }
    }
    spelled
}

/// `n` as a year: the cardinal in French.
fn year(n: u64) -> String {
    words(n, Num2Words::year)
}

/// A whole number written in `digits`: each leading zero said (« 06 » is
/// « zéro six »), and the digits themselves past `u64`.
fn digits(digits: &str, gender: Gender) -> String {
    let rest = digits.trim_start_matches('0');
    let mut said = vec!["zéro".to_owned(); digits.len() - rest.len()];
    if !rest.is_empty() {
        said.push(
            rest.parse::<u64>()
                .map_or_else(|_past_u64| rest.to_owned(), |n| cardinal(n, gender)),
        );
    }
    said.join(" ")
}

/// A phone number or a long reference, read by pairs: « zéro six, douze ».
fn pairs(run: &str) -> String {
    let odd = run.len() % 2 == 1;
    let mut said = Vec::with_capacity(run.len().div_ceil(2));
    let mut rest = run;
    while !rest.is_empty() {
        let len = if odd && said.len() == 1 { 1 } else { 2 };
        let (pair, tail) = rest.split_at(len.min(rest.len()));
        said.push(digits(pair, Gender::Masculine));
        rest = tail;
    }
    said.join(", ")
}
