//! English rules for reading a sentence aloud: thousands by a comma, a
//! decimal point, ISO dates, « 2:30 pm », English decades and units.

use num2words::Num2Words;

use super::language::{PHONE_DIGITS, Reading};
use super::pieces::{
    self, NO_SEPARATOR, Number, Piece, gap, listed, mark, number, word, word_before,
};
use super::regnal::REGNAL;
use super::spell::{Gender, spelled};
use super::units::Unit;
use crate::words::{decimal_words, digits_at};

/// Words after which a Roman numeral is a plain number: « World War II ».
pub(super) const NUMBERED: &[&str] = &[
    "chapter", "part", "book", "act", "scene", "appendix", "season", "episode", "level", "class",
    "war", "title", "stage", "step", "type",
];

/// Words before which a Roman numeral is an ordinal: « XXI century ».
pub(super) const CENTURY: &[&str] = &["century", "centuries", "millennium"];

/// English words after which four digits are a year: « in 1990 ».
const BEFORE_YEAR: &[&str] = &[
    "in", "since", "from", "until", "till", "by", "of", "year", "around", "circa", "before",
    "after", "during",
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub(super) static RULES: Reading = Reading {
    separators,
    date,
    time,
    ordinal_word,
    decade: Some(decade),
    quantity,
    plain,
    minus: "minus ",
    number_word: "number",
    roman_in_context,
};

/// Separators of an English sentence: spaces group thousands, a dot stays a
/// decimal point and dotted numbers are split.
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
        while chars.get(end) == Some(&'.') {
            let group = digits_at(chars, end + 1);
            if group == 0 {
                break;
            }
            dots.push(end);
            end += 1 + group;
        }
        if dots.len() >= 2 {
            for dot in dots {
                parsed[dot] = NO_SEPARATOR;
            }
        }
        i = end;
    }
    parsed
}

/// « 2026-12-13 » in English.
fn date(p: &[Piece], i: usize) -> Option<(String, usize)> {
    let (first, sep, second) = (number(p, i)?, mark(p, i + 1)?, number(p, i + 2)?);
    if sep != '-' || first.text.len() != 4 || second.text.len() != 2 || mark(p, i + 3) != Some(sep)
    {
        return None;
    }
    let last = number(p, i + 4).filter(|last| last.text.len() == 2)?;
    let day = last.plain(2)?;
    let month = second.plain(2)?;
    let year_value = first.plain(4)?;
    if !(1..=31).contains(&day) {
        return None;
    }
    let month = usize::try_from(month).ok()?.checked_sub(1)?;
    Some((
        format!(
            "{} {} {}",
            MONTHS.get(month)?,
            ordinal(day),
            year(year_value)
        ),
        i + 5,
    ))
}

/// « 2:30 pm », « 3 pm », « 14:30 ».
fn time(p: &[Piece], i: usize) -> Option<(String, usize)> {
    let hours = number(p, i)?.plain(2)?;
    let (minutes, next) = if mark(p, i + 1) == Some(':') {
        let minutes = number(p, i + 2).filter(|m| m.text.len() == 2)?;
        (Some(minutes.plain(2)?), i + 3)
    } else {
        (None, i + 1)
    };
    if hours > 23 || minutes.is_some_and(|m| m > 59) || mark(p, next) == Some(':') {
        return None;
    }
    english_time(p, hours, minutes, next)
}

/// An English time, its « am » or « pm » read as letters, as the text
/// normalization of NVIDIA's `NeMo` reads them (« two thirty p m »).
fn english_time(
    p: &[Piece],
    hours: u64,
    minutes: Option<u64>,
    next: usize,
) -> Option<(String, usize)> {
    let after = gap(p, next);
    let meridiem = word(p, after).and_then(|w| match w.to_ascii_lowercase().as_str() {
        "am" => Some("a m"),
        "pm" => Some("p m"),
        _ => None,
    });
    if minutes.is_none() && (meridiem.is_none() || hours > 12) {
        return None;
    }
    let mut said = cardinal(hours, Gender::Masculine);
    if let Some(minutes) = minutes {
        match minutes {
            0 if meridiem.is_some() => {}
            0 if hours <= 12 => said.push_str(" o'clock"),
            0 => said.push_str(" hundred"),
            1..=9 => {
                said.push_str(" oh ");
                said.push_str(&cardinal(minutes, Gender::Masculine));
            }
            _ => {
                said.push(' ');
                said.push_str(&cardinal(minutes, Gender::Masculine));
            }
        }
    }
    match meridiem {
        Some(letters) => {
            said.push(' ');
            said.push_str(letters);
            Some((said, after + 1))
        }
        None => Some((said, next)),
    }
}

/// The ordinal `value` with its written English `suffix`.
fn ordinal_word(value: u64, suffix: &str) -> Option<String> {
    match suffix {
        "st" | "nd" | "rd" | "th" => Some(ordinal(value)),
        _ => None,
    }
}

/// An English decade: « 1990s » is « nineteen nineties ».
fn decade(p: &[Piece], i: usize, n: &Number) -> Option<(String, usize)> {
    if word(p, i + 1)? != "s" {
        return None;
    }
    let value = n.plain(4)?;
    if value < 10 || value % 10 != 0 {
        return None;
    }
    let words = if (1100..2100).contains(&value) {
        year(value)
    } else {
        cardinal(value, Gender::Masculine)
    };
    let said = match words.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => words + "s",
    };
    Some((said, i + 2))
}

/// `n` with its unit: « twelve point five kilometres ».
fn quantity(n: &Number, unit: Unit) -> String {
    let int: Option<u64> = n.int.parse().ok();
    if unit.money()
        && let Some(cents) = n.frac.as_deref().filter(|f| f.len() == 2)
    {
        let mut said = format!(
            "{} {}",
            digits(&n.int, Gender::Masculine),
            unit_name(unit, plural(int, None))
        );
        if let Some(cents) = cents.parse::<u64>().ok().filter(|c| *c > 0) {
            said.push(' ');
            said.push_str(&cardinal(cents, Gender::Masculine));
        }
        return said;
    }
    let words = match &n.frac {
        None => digits(&n.int, Gender::Masculine),
        Some(frac) => decimal_words(&n.int, frac, jarvis_protocol::Lang::En),
    };
    format!(
        "{words} {}",
        unit_name(unit, plural(int, n.frac.as_deref()))
    )
}

/// An English unit is plural for anything but exactly one, decimals included.
fn plural(int: Option<u64>, frac: Option<&str>) -> bool {
    int != Some(1) || frac.is_some_and(|f| f.bytes().any(|b| b != b'0'))
}

/// A number alone in English: a phone number by pairs, a year after « in »,
/// else the cardinal or the decimal.
fn plain(p: &[Piece], i: usize, n: &Number) -> String {
    if let Some(frac) = &n.frac {
        return decimal_words(&n.int, frac, jarvis_protocol::Lang::En);
    }
    if n.text.len() >= PHONE_DIGITS
        && n.text.bytes().all(|b| b.is_ascii_digit())
        && (n.text.starts_with('0') || after_plus_sign(p, i))
    {
        return pairs(&n.text);
    }
    if let Some(value) = n.plain(4).filter(|v| (1000..2100).contains(v))
        && word_before(p, i).is_some_and(|w| listed(BEFORE_YEAR, w) || MONTHS.contains(&w))
    {
        return year(value);
    }
    digits(&n.int, Gender::Masculine)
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

/// A Roman numeral in its English context. Only I, V and X make a sovereign's
/// or a century's numeral, a single one of them after a reigning first name
/// only; an « I » is a sovereign's only before a punctuation mark
/// (« Elizabeth I. »), never in « Then I went ».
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
    let pronoun = w == "I"
        && !matches!(
            p.get(i + 1),
            None | Some(Piece::Mark('.' | ',' | ';' | ':' | '!' | '?' | ')'))
        );
    let lettered = w.len() == 1 && !listed(REGNAL, before);
    if !small || !named || lettered || pronoun {
        return None;
    }
    Some(format!("the {}", ordinal(value)))
}

/// The English name of `unit`, plural or not.
fn unit_name(unit: Unit, plural: bool) -> &'static str {
    let names: [&str; 2] = match unit {
        Unit::Percent => ["percent", "percent"],
        Unit::Celsius => ["degree Celsius", "degrees Celsius"],
        Unit::Fahrenheit => ["degree Fahrenheit", "degrees Fahrenheit"],
        Unit::Degree => ["degree", "degrees"],
        Unit::Euro => ["euro", "euros"],
        Unit::Dollar => ["dollar", "dollars"],
        Unit::Pound => ["pound", "pounds"],
        Unit::Speed => ["kilometre per hour", "kilometres per hour"],
        Unit::MetrePerSecond => ["metre per second", "metres per second"],
        Unit::Kilometre => ["kilometre", "kilometres"],
        Unit::SquareKilometre => ["square kilometre", "square kilometres"],
        Unit::Metre => ["metre", "metres"],
        Unit::SquareMetre => ["square metre", "square metres"],
        Unit::CubicMetre => ["cubic metre", "cubic metres"],
        Unit::Centimetre => ["centimetre", "centimetres"],
        Unit::Millimetre => ["millimetre", "millimetres"],
        Unit::Kilogram => ["kilogram", "kilograms"],
        Unit::Gram => ["gram", "grams"],
        Unit::Milligram => ["milligram", "milligrams"],
        Unit::Litre => ["litre", "litres"],
        Unit::Millilitre => ["millilitre", "millilitres"],
        Unit::Centilitre => ["centilitre", "centilitres"],
        Unit::Hour => ["hour", "hours"],
        Unit::Minute => ["minute", "minutes"],
        Unit::Second => ["second", "seconds"],
        Unit::Millisecond => ["millisecond", "milliseconds"],
        Unit::Terabyte => ["terabyte", "terabytes"],
        Unit::Gigabyte => ["gigabyte", "gigabytes"],
        Unit::Megabyte => ["megabyte", "megabytes"],
        Unit::Kilobyte => ["kilobyte", "kilobytes"],
        Unit::Gigahertz => ["gigahertz", "gigahertz"],
        Unit::Megahertz => ["megahertz", "megahertz"],
        Unit::Kilohertz => ["kilohertz", "kilohertz"],
        Unit::Hertz => ["hertz", "hertz"],
        Unit::KilowattHour => ["kilowatt-hour", "kilowatt-hours"],
        Unit::Kilowatt => ["kilowatt", "kilowatts"],
        Unit::Watt => ["watt", "watts"],
        Unit::Volt => ["volt", "volts"],
    };
    names[usize::from(plural)]
}

/// `n` in words, built by `build` from a `num2words` builder.
fn words(n: u64, build: impl FnOnce(Num2Words) -> Num2Words) -> String {
    let words = spelled(n, num2words::Lang::English, build).unwrap_or_else(|| n.to_string());
    // `num2words` writes the British « two hundred and five »; the voice
    // reads the American form, without « and ».
    words
        .split(' ')
        .filter(|word| *word != "and")
        .collect::<Vec<_>>()
        .join(" ")
}

/// `n` as a cardinal: « twenty-one ».
fn cardinal(n: u64, gender: Gender) -> String {
    words(n, |number| match gender {
        Gender::Feminine => number.prefer("feminine"),
        Gender::Masculine => number,
    })
}

/// `n` as an ordinal: « twenty-first ».
fn ordinal(n: u64) -> String {
    words(n, Num2Words::ordinal)
}

/// `n` as a year: « nineteen ninety ».
fn year(n: u64) -> String {
    words(n, Num2Words::year)
}

/// A whole number written in `digits`: each leading zero said (« 06 » is
/// « zero six »), and the digits themselves past `u64`.
fn digits(digits: &str, gender: Gender) -> String {
    let rest = digits.trim_start_matches('0');
    let mut said = vec!["zero".to_owned(); digits.len() - rest.len()];
    if !rest.is_empty() {
        said.push(
            rest.parse::<u64>()
                .map_or_else(|_past_u64| rest.to_owned(), |n| cardinal(n, gender)),
        );
    }
    said.join(" ")
}

/// A phone number or a long reference, read by pairs: « zero six, twelve ».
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
