//! Every length of a sentence, and those nobody can count.

use std::time::Duration;

use strsim::osa_distance;

use super::context::{after_from_now, is_a_part, is_changed, is_in_a_range, is_repeated};
use super::sum::{Sum, at_the_start};
use super::unit::{Unit, digits};
use super::vocabulary::{
    AND, BEFORE_TIMER, CLOCK, FROM_AN_EVENT, FROM_NOW, LEADS, MOMENTS, PLURAL_UNITS, TIMERS, VAGUE,
    is_a_number, is_a_unit,
};
use super::words::words;
use super::{en, fr};
use crate::heard::heard;

/// How far « minuuutes » may be from the name of a unit.
const UNREAD_MISTAKES: usize = 3;

heard! {
    /// What follows a length that says how often: « 5 minutes par jour ».
    PER: &'static str;
    /// What takes something from a length: « deux heures moins le quart ».
    SUBTRACTING: &'static str;
}

/// The lengths a sentence holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Lengths {
    /// Each length read.
    pub(super) read: Vec<Duration>,
    /// Whether it holds one nobody can count: « quelques minutes », « 5 à 10
    /// minutes ».
    pub(super) vague: bool,
}

/// What the words of a sentence hold.
#[derive(Debug, Default)]
struct Scan {
    lengths: Lengths,
    /// Whether something vague cannot be hours of the clock, as « 8 h ou 9 h »
    /// can, or says how often: « toutes les dix minutes ».
    surely_vague: bool,
    /// Whether « moins » takes something from a length: « deux heures moins le
    /// quart ».
    less: bool,
    /// How many of the lengths may be hours of the clock.
    clock: usize,
    /// Whether a unit stands outside of every length.
    left: bool,
}

/// Every length `text` holds, wherever it stands.
pub(super) fn lengths(text: &str) -> Lengths {
    let words = words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    scan(&words).lengths
}

/// What `words` hold.
fn scan(words: &[&str]) -> Scan {
    let mut found = Scan::default();
    let mut at = 0;
    while at < words.len() {
        let (before, rest) = words.split_at(at);
        if let Some(sum) = at_the_start(rest) {
            let after = &rest[sum.taken..];
            found.clock += usize::from(sum.of_the_clock);
            let per = after.first().is_some_and(|word| PER.contains(word));
            found.surely_vague |= is_repeated(before) && !sum.of_the_clock;
            let less = |word: Option<&&str>| word.is_some_and(|word| SUBTRACTING.contains(word));
            if per || is_changed(before) || is_in_a_range(before, rest, after) {
                found.lengths.vague = true;
                found.surely_vague |= !sum.of_the_clock || is_a_part(before);
            } else if less(before.last()) || less(after.first()) {
                found.less = true;
            } else {
                found.lengths.read.extend(shared_unit(before, rest, sum));
                found.lengths.read.push(Duration::from_secs(sum.seconds));
            }
            at += sum.taken;
            continue;
        }
        if VAGUE.contains(&words[at]) {
            if let Some(unit) = (at..at + 4).find(|at| is_a_unit(words, *at)) {
                found.lengths.vague = true;
                found.surely_vague = true;
                at = unit;
            }
        } else {
            let left = is_a_unit(words, at);
            found.left |= left;
            // « 7,8 minutes » may be a range, « 1.500 » fifteen hundred.
            let uncertain = before.last().is_some_and(|word| word.contains(['.', ',']));
            if left && (uncertain || is_a_part(before)) {
                found.lengths.vague = true;
                found.surely_vague = true;
            }
        }
        at += 1;
    }
    found
}

/// The length of the first number of « 5 et 10 minutes », two lengths.
fn shared_unit(before: &[&str], rest: &[&str], sum: Sum) -> Option<Duration> {
    let [.., number, and] = before else {
        return None;
    };
    if !AND.contains(and) {
        return None;
    }
    digits(number)?;
    let unit = rest.get(1).filter(|_| sum.taken == 2)?;
    let first = at_the_start(&[number, unit])?;
    Some(Duration::from_secs(first.seconds))
}

/// Whether `said` speaks of a length that [`super::read()`] does not give:
/// « quelques minutes », « 5 à 10 minutes ». For a `timer`, any unit does
/// unless a `start` is said too (« dix minutes à 18 h »): the length is then
/// beside it. For a reminder, « dans » must announce it, or nobody can count
/// it: « 9 heures 30 minutes » is an hour.
#[must_use]
pub(crate) fn is_unread(said: &str, timer: bool, start: bool) -> bool {
    let words = words(said);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let found = scan(&words);
    let from_now = after_from_now(&words);
    if found.lengths.vague && (timer || from_now.is_some()) || found.surely_vague && !start {
        return true;
    }
    if start {
        // « 2h moins 5 », and not « jusqu'à deux heures moins cinq ».
        let less = found.less && !words.iter().any(|word| CLOCK.contains(word));
        return timer && (found.left || less);
    }
    let speaks = |words: &[&str]| {
        (0..words.len()).any(|at| {
            is_a_unit(words, at) || is_nearly_a_unit(words, at) || MOMENTS.contains(&words[at])
        })
    };
    // « Dix minutes » and a word nobody knows, without « avant », which the
    // model counts from the hour of the event.
    let plain = found.clock == 0 && !found.lengths.read.is_empty();
    let unknown = plain && !words.iter().any(|word| FROM_AN_EVENT.contains(word));
    if timer {
        speaks(&words)
    } else {
        unknown || from_now.is_some_and(speaks)
    }
}

/// Whether the word at `at`, after a number, may be a unit: « 10 minuuutes ».
fn is_nearly_a_unit(words: &[&str], at: usize) -> bool {
    let word = words[at];
    words[..at].last().is_some_and(|before| is_a_number(before))
        && word.chars().count() >= 5
        && PLURAL_UNITS.iter().any(|unit| {
            unit.chars().next() == word.chars().next()
                && osa_distance(unit, word) <= UNREAD_MISTAKES
        })
}

/// Whether `said` holds lengths, and `request` each of them, in any words:
/// « 90 minutes » and « 1h30 ».
#[must_use]
pub(crate) fn lasts_as_long(request: &str, said: &str) -> bool {
    let wanted = lengths(said).read;
    let asked = lengths(request).read;
    !wanted.is_empty() && wanted.iter().all(|length| asked.contains(length))
}

/// Whether a request that says `request` gives every length of `said`, written
/// the same way or not. A length the request holds and that is not understood
/// gives none; a number it holds alone, or with a typing mistake, gives
/// itself.
#[must_use]
pub(crate) fn gives(request: &str, said: &str) -> bool {
    if lengths(said).read.is_empty() || lasts_as_long(request, said) {
        return true;
    }
    let known = words(request);
    let asked = scan(&known.iter().map(String::as_str).collect::<Vec<_>>());
    if asked.lengths.vague || asked.less || !asked.lengths.read.is_empty() {
        return false;
    }
    let digits_known = words(said)
        .iter()
        .filter(|word| is_a_number(word))
        .all(|number| known.contains(number));
    digits_known || are_the_words_of(request, said)
}

/// Whether every word of `said` that may be a number is one of `request`, or
/// one with a letter wrong in it.
fn are_the_words_of(request: &str, said: &str) -> bool {
    let plain = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric() && !['.', ','].contains(&c))
            .map(|word| word.trim_matches(['.', ',']))
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let known = plain(request);
    plain(said)
        .iter()
        .filter(|word| {
            let word = word.as_str();
            Unit::of(word).is_none()
                && !FROM_NOW.contains(&word)
                && !LEADS.contains(&word)
                && !TIMERS.contains(&word)
                && (is_a_number(word) || !BEFORE_TIMER.contains(&word))
        })
        .all(|word| {
            known.iter().any(|known| {
                known == word
                    || digits(known).is_none()
                        && known.chars().next() == word.chars().next()
                        && strsim::osa_distance(known, word) <= 1
            })
        })
}
