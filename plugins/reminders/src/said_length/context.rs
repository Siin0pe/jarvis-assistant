//! What the words around a length say of it.

use super::neutral::is_neutral;
use super::numbers::resembles_a_number;
use super::unit::{ONE_ARTICLES, Unit, count, digits};
use super::vocabulary::{
    AFTER_NUMBER, AFTER_PART, AND, BOUNDS, CORRECTING, DAY_PARTS, FRACTIONS, FROM_NOW, HEDGES,
    MULTIPLES, OR, RANGES, REACHES, TIMES, is_a_number, is_a_unit,
};
use super::{en, fr};
use crate::heard::heard;

/// The first hour that « d'ici 18 h » gives on the clock.
const CLOCK_FROM: u64 = 13;

/// The first number that is no hour of the clock: « d'ici 24 heures ».
const CLOCK_TO: u64 = 24;

heard! {
    /// « D'ici » gives a length or an hour of the clock.
    SOON: &'static str;
    /// Words between a bound and its length: « moins de dix minutes ».
    OF_BOUND: &'static str;
    /// Words between a part and the length it is taken of.
    PART_LINKS: &'static str;
    /// Words before a length that say how often.
    REPEATED: &'static [&'static str];
    /// Words that open a range: « entre 5 et 10 ».
    RANGE_OPENERS: &'static str;
    /// The articles of « une heure », "an hour".
    ONE_HOUR: &'static str;
}

/// Whether the word at `at` counts what follows from now: « dans dix
/// minutes », « dans l'heure », and not « dans l'après-midi », « d'ici 18 h ».
pub(super) fn counts_from_now(words: &[&str], at: usize) -> bool {
    let after = words.get(at + 1..).unwrap_or_default();
    FROM_NOW.contains(&words[at])
        && match after {
            [] => false,
            [article, next, ..] if DAY_PARTS.contains(article) => {
                is_a_number(next) || next.len() > 1 && Unit::of(next).is_some()
            }
            [article] if DAY_PARTS.contains(article) => false,
            [..] if SOON.contains(&words[at]) => {
                // « D'ici environ une heure », « d'ici moins de deux heures »
                let skipped = after
                    .iter()
                    .take_while(|word| {
                        is_neutral(word) && count(word).is_none() || BOUNDS.contains(word)
                    })
                    .count();
                let first = at + 1 + skipped;
                let (Some(next), Some(unit)) = (words.get(first), words.get(first + 1)) else {
                    return false;
                };
                let clock = digits(next).is_some_and(|hour| (CLOCK_FROM..CLOCK_TO).contains(&hour))
                    && Unit::of(unit) == Some(Unit::Hour);
                !clock && (count(next).is_some() || is_a_unit(words, first + 1))
            }
            [..] => true,
        }
}

/// The words after « dans », when it counts from now.
pub(super) fn after_from_now<'a>(words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let at = (0..words.len()).find(|at| counts_from_now(words, *at))?;
    words.get(at + 1..)
}

/// Whether the words before a length make it another one: « moins de »,
/// « la moitié d'une heure », « quarrente cinq minutes ».
pub(super) fn is_changed(before: &[&str]) -> bool {
    matches!(before, [.., bound, of] if BOUNDS.contains(bound) && OF_BOUND.contains(of))
        || before.last().is_some_and(|word| resembles_a_number(word))
        || is_a_part(before)
}

/// Whether the words before a length say how often: « toutes les dix minutes ».
pub(super) fn is_repeated(before: &[&str]) -> bool {
    REPEATED.iter().any(|phrase| before.ends_with(phrase))
}

/// Whether the words before a length take a part or several of it: « la moitié
/// d'une heure », "half of ten minutes", « 2 fois dix minutes ».
pub(super) fn is_a_part(before: &[&str]) -> bool {
    let before = match before {
        [before @ .., of] if PART_LINKS.contains(of) => before,
        _ => before,
    };
    match before {
        [.., number, times] if TIMES.contains(times) => is_a_number(number) && *number != "1",
        [.., word] => FRACTIONS.contains(word) || MULTIPLES.contains(word),
        [] => false,
    }
}

/// Whether `length`, the words from its first one, is one end of a range, with
/// `after` it: « 5 à 10 minutes », « 2-3 minutes », « 10 minutes ou 15 »,
/// « entre 5 et 10 minutes », « 45 minutes à une heure ».
pub(super) fn is_in_a_range(before: &[&str], length: &[&str], after: &[&str]) -> bool {
    let between = |words: &[&str]| words.iter().any(|word| RANGE_OPENERS.contains(word));
    let unit = |words: &[&str]| {
        let last = words.len().checked_sub(1)?;
        Unit::of(words[last]).filter(|_| is_a_unit(words, last))
    };
    let number = |words: &[&str]| words.last().is_some_and(|word| counts(word));
    let own = length.get(1).and_then(|word| Unit::of(word));
    let hedged = before.iter().rev().take_while(|word| HEDGES.contains(word));
    let hedged = hedged.count();
    if hedged > 0 {
        let first = &before[..before.len() - hedged];
        if first.last().is_some_and(|word| is_a_number(word))
            || unit(first).is_some_and(|unit| own == Some(unit))
        {
            return true;
        }
    }
    let ends = length.first().is_some_and(|word| counts(word))
        && match before {
            [before @ .., link] if AND.contains(link) => {
                between(before) && (number(before) || unit(before).is_some())
            }
            [before @ .., link] if OR.contains(link) => number(before) || unit(before).is_some(),
            // « Dix minutes à 18 h » is no range.
            [before @ .., link] if RANGES.contains(link) => {
                number(before)
                    || unit(before).is_some_and(|unit| {
                        is_one_hour(length)
                            || length.get(1).and_then(|word| Unit::of(word)) == Some(unit)
                    })
            }
            // « Dix minutes et un 20 minutes »
            [.., link, "1"] if AND.contains(link) => false,
            [] => false,
            [.., number] => is_a_number(number),
        };
    // « Dix minutes, non, quinze »
    let corrections = after
        .iter()
        .take_while(|word| HEDGES.contains(word))
        .count();
    let again = after
        .get(corrections)
        .is_some_and(|next| corrections > 0 && is_a_number(next) && *next != "1");
    // « 5 minutes, 10 max », and not « 10 minutes, 12 œufs »
    let listed = matches!(after, [",", _, rest @ ..]
        if rest.first().is_none_or(|word| AFTER_PART.contains(word) || AFTER_NUMBER.contains(word)));
    // « Une heure, deux heures », « 10 minutes pour les pâtes, non 12 »
    let twice = matches!(after, [next, unit, ..]
        if is_a_number(next) && own.is_some() && Unit::of(unit) == own);
    let corrected = after
        .windows(2)
        .any(|pair| CORRECTING.contains(&pair[0]) && is_a_number(pair[1]));
    let starts = again
        || listed
        || twice
        || corrected
        || match after {
            // « Dix minutes ou une heure », and not « ou un truc comme ça ».
            [link, next, rest @ ..] if OR.contains(link) => {
                is_a_number(next) && *next != "1"
                    || counts(next) && rest.first().is_some_and(|word| Unit::of(word).is_some())
                    || BOUNDS.contains(next)
            }
            [link, next @ ..] if REACHES.contains(link) => is_one_hour(next),
            _ => false,
        };
    ends || starts || before.last().is_some_and(|word| between(&[word]))
}

/// Whether `word` counts something: « 5 », « une ».
fn counts(word: &str) -> bool {
    is_a_number(word) || ONE_ARTICLES.contains(&word)
}

/// Whether `words` start with « une heure », which ends « 45 minutes à une
/// heure » more often than it is one o'clock.
fn is_one_hour(words: &[&str]) -> bool {
    matches!(words, [one, unit, ..]
        if (*one == "1" || ONE_HOUR.contains(one)) && Unit::of(unit) == Some(Unit::Hour))
}
