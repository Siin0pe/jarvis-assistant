//! The length of time at the start of some words: « une heure et demie »,
//! « 2 minutes 30 ».

use super::unit::{Unit, collective, count, decimal, digits};
use super::vocabulary::{AFTER_NUMBER, AFTER_PART};

/// A length read at the start of some words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sum {
    pub(super) seconds: u64,
    /// Whether it may be an hour of the clock: « huit heures trente ».
    pub(super) of_the_clock: bool,
    /// How many words it takes.
    pub(super) taken: usize,
}

/// One part of a length, and how many words it takes.
struct Part {
    seconds: u64,
    unit: Unit,
    of_the_clock: bool,
    taken: usize,
}

/// The longest length at the start of `words`.
pub(super) fn at_the_start(words: &[&str]) -> Option<Sum> {
    let mut sum = Sum {
        seconds: 0,
        of_the_clock: false,
        taken: 0,
    };
    let mut last: Option<Unit> = None;
    let starts_with_a_fraction = fraction(words, None).is_some();
    loop {
        let rest = words.get(sum.taken..).unwrap_or_default();
        let joined = usize::from(last.is_some() && matches!(rest, ["et" | "and", ..]));
        let rest = rest.get(joined..).unwrap_or_default();
        let part = fraction(rest, last)
            .or_else(|| rounded(rest))
            .or_else(|| counted(rest))
            .or_else(|| unsaid(rest, last))
            // « Dix minutes, deux heures » is two lengths.
            .filter(|part| last.is_none_or(|last| part.unit < last))
            // « Un quart d'heure, vingt minutes » is a range.
            .filter(|_| joined > 0 || last.is_none() || !starts_with_a_fraction);
        let Some(part) = part else {
            break;
        };
        sum.seconds += part.seconds;
        sum.of_the_clock |= part.of_the_clock;
        sum.taken += joined + part.taken;
        last = Some(part.unit);
    }
    (sum.seconds > 0).then_some(sum)
}

/// « Dix minutes », "one and a half hours".
fn counted(words: &[&str]) -> Option<Part> {
    let (number, unit, half, taken) = match words {
        [number, "and", "a", "half", unit, ..] => (number, unit, true, 5),
        [number, unit, ..] => (number, unit, false, 2),
        _ => return None,
    };
    let (number, unit) = (count(number)?, Unit::of(unit)?);
    let half_seconds = if half { unit.seconds() / 2 } else { 0 };
    Some(Part {
        seconds: number * unit.seconds() + half_seconds,
        unit,
        of_the_clock: unit == Unit::Hour && !half,
        taken,
    })
}

/// The unit that is not said: « une heure trente », « 2 minutes 30 ». What
/// follows must not be what the number counts: « 2 heures, 12 invités ».
fn unsaid(words: &[&str], last: Option<Unit>) -> Option<Part> {
    let [number, after @ ..] = words else {
        return None;
    };
    // « 5 minutes et un de 10 minutes »
    let count = digits(number).filter(|count| *count < 60 && *count != 1)?;
    let ends = |word: &&str| AFTER_NUMBER.contains(word) || AFTER_PART.contains(word);
    if !after.first().is_none_or(ends) {
        return None;
    }
    let unit = match last? {
        Unit::Hour => Unit::Minute,
        Unit::Minute => Unit::Second,
        Unit::Second => return None,
    };
    Some(Part {
        seconds: count * unit.seconds(),
        unit,
        of_the_clock: false,
        taken: 1,
    })
}

/// A decimal number or a collective name, never of the clock: « 1,5 heure »,
/// « une dizaine de minutes », "a couple of minutes".
fn rounded(words: &[&str]) -> Option<Part> {
    let part = |seconds, unit, taken| Part {
        seconds,
        unit,
        of_the_clock: false,
        taken,
    };
    if let [number, unit, ..] = words
        && let Some(unit) = Unit::of(unit)
        && let Some(seconds) = decimal(number, unit)
    {
        return Some(part(seconds, unit, 2));
    }
    let (number, name, taken) = match words {
        [number, name, ..] if collective(name).is_some() => (count(number)?, name, 2),
        [name, ..] => (1, name, 1),
        [] => return None,
    };
    let each = collective(name)?;
    let after = words.get(taken..)?;
    let link = usize::from(matches!(after, ["de" | "d" | "of", ..]));
    let unit = Unit::of(after.get(link)?)?;
    Some(part(number * each * unit.seconds(), unit, taken + link + 1))
}

/// A half or quarters, of the unit they name (« trois quarts d'heure », "half
/// an hour") or of `last` (« une heure et demie »).
fn fraction(words: &[&str], last: Option<Unit>) -> Option<Part> {
    let (quarters, taken) = match words {
        [number, "quart" | "quarts" | "quarter" | "quarters", ..] => (count(number)?, 2),
        ["quart" | "quarter", ..] => (1, 1),
        // « Deux demi-heures »
        [number, "demi" | "demie" | "half", ..] => (count(number)? * 2, 2),
        ["demi" | "demie" | "half", ..] => (2, 1),
        _ => return None,
    };
    let after = words.get(taken..).unwrap_or_default();
    let link = match after {
        // « Le quart d'une heure »
        ["d" | "of", "an" | "a" | "1" | "une", ..] => 2,
        ["d" | "de" | "an" | "a" | "of", ..] => 1,
        _ => 0,
    };
    let named = after.get(link).and_then(|word| Unit::of(word));
    let (whole, taken) = match (named, last) {
        (Some(unit), _) => (unit, taken + link + 1),
        (None, Some(last)) => (last, taken),
        (None, None) => return None,
    };
    Some(Part {
        seconds: quarters * whole.seconds() / 4,
        // Half an hour is minutes: « une heure et une demi-heure »; alone,
        // minutes may follow it: « une demi-heure et 5 minutes ».
        unit: match whole {
            Unit::Hour if last.is_none() => Unit::Hour,
            Unit::Hour => Unit::Minute,
            Unit::Minute | Unit::Second => Unit::Second,
        },
        of_the_clock: false,
        taken,
    })
}
