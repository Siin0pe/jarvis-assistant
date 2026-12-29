//! The one length some words give, whole.

use std::time::Duration;

use super::change::{Change, change_of};
use super::context::{after_from_now, counts_from_now, is_changed};
use super::neutral::{are_neutral, is_neutral};
use super::numbers::resembles_a_number;
use super::resize::is_resizing;
use super::sum::at_the_start;
use super::unit::{Unit, collective};
use super::vocabulary::{
    AFTER_NUMBER, AFTER_PART, ALTERING, BEFORE_TIMER, BEFORE_WORDS, CLOCK, DAY_PARTS, FRACTIONS,
    FROM_NOW, HEDGES, LEADS, NEGATIONS, NOW_TAILS, PURPOSE, RANGES, TIMERS, VAGUE, is_a_number,
    is_a_unit,
};
use super::words::{holds_a_feeling, words};
use super::{en, fr};
use crate::heard::heard;

heard! {
    /// What makes a number a day: « le 15 ».
    DATE_ARTICLES: &'static str;
    /// Words that tie what a length comes before: « avant de partir ».
    ACTION_LINKS: &'static str;
    /// Words that make a length the name of something: « un 10 minutes ».
    NAMING_A_LENGTH: &'static str;
}

/// What the user's words say of a length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaidLength {
    /// This long, from now.
    Of(Duration),
    /// This long for a timer, or an hour of the clock: « 18 h 30 ». After
    /// « pour » (`purpose`), any hour may be one: « pour trois heures ».
    OrClock {
        /// The length, or the time since midnight.
        length: Duration,
        /// Whether « pour » or "for" stands before it.
        purpose: bool,
    },
    /// A number and no unit: « dans dix », « dix ».
    NoUnit,
}

/// The length that `said` gives, whole, or `None` when it gives none, or
/// anything else with it. A `timer` counts a length where a reminder may give
/// an hour.
#[must_use]
pub(crate) fn read(said: &str, timer: bool) -> Option<SaidLength> {
    let words = words(said);
    let mut words: Vec<&str> = words.iter().map(String::as_str).collect();
    let timer = timer || words.iter().any(|word| TIMERS.contains(word));
    // « Une petite heure » is no hour of the clock.
    let mut from_now = holds_a_feeling(said);
    let mut clock = false;
    let mut purpose = false;
    for tail in &*NOW_TAILS {
        if let Some(at) = words
            .windows(tail.len())
            .position(|window| window == *tail)
            .filter(|at| *at > 0)
        {
            words.drain(at..at + tail.len());
            from_now = true;
        }
    }
    // « Réduis-le à cinq minutes »: the word leaves the length whole.
    if change_of(&words) == Change::Whole {
        words.retain(|word| !is_resizing(word));
    }
    // « Non, quinze minutes » takes back what was said before.
    if let [first, _, ..] = words[..]
        && NEGATIONS.contains(&first)
    {
        words.remove(0);
    }
    let mut understood = true;
    for at in 0..words.len() {
        let (before, rest) = words.split_at(at);
        let (first, after) = rest.split_first()?;
        if let Some(sum) = at_the_start(rest) {
            let length = Duration::from_secs(sum.seconds);
            let explicit = (0..at).any(|at| counts_from_now(&words, at));
            if is_changed(before)
                || !(sum.of_the_clock || understood && are_neutral(&rest[sum.taken..]))
                || !says_nothing_more(rest.get(sum.taken..)?, explicit, timer)
                || sum.of_the_clock && clock
            {
                return None;
            }
            return Some(if sum.of_the_clock && !from_now {
                SaidLength::OrClock { length, purpose }
            } else {
                SaidLength::Of(length)
            });
        }
        if is_a_number(first) {
            let dated = before
                .last()
                .is_some_and(|word| DATE_ARTICLES.contains(word));
            // « 4 personnes, dix minutes », « un minuteur »; « dans deux
            // jours, 14 h » is an hour.
            if !dated && after.first().is_some_and(|next| is_counted(first, next)) {
                from_now = false;
                continue;
            }
            // « Le 15 » is a day; « à dix », « pour dix » may be ten o'clock.
            let alone = after
                .iter()
                .take_while(|word| !PURPOSE.contains(word))
                .all(|word| AFTER_NUMBER.contains(word));
            let sure = timer || from_now || before.is_empty();
            return (alone && sure && !dated).then_some(SaidLength::NoUnit);
        }
        if FROM_NOW.contains(first) {
            from_now |= counts_from_now(&words, at);
        } else if CLOCK.contains(first) {
            clock = true;
        } else if LEADS.contains(first) {
            from_now |= timer;
        } else if PURPOSE.contains(first) {
            purpose = true;
        } else if changes_a_length(first) || Unit::of(first).is_some() {
            return None;
        } else {
            // What « 4 personnes » counts changes nothing.
            let named = before.last().is_some_and(|word| is_a_number(word));
            understood &= named || purpose || is_neutral(first);
        }
        // « Tu peux me mettre un minuteur de 5 minutes »: what stands before
        // the timer or « dans » is the request.
        understood |= TIMERS.contains(first) || FROM_NOW.contains(first);
    }
    None
}

/// Whether a length beside `word` is not understood: « moins », « quelques »,
/// « quarrente ».
fn changes_a_length(word: &str) -> bool {
    ALTERING.contains(&word) || VAGUE.contains(&word) || resembles_a_number(word)
}

/// Whether `word`, after `number`, is what it counts, and nothing of a
/// length: « un minuteur », « 4 personnes ». A word in the singular after
/// another number is not, nor « max »: « dix voire quinze minutes ».
fn is_counted(number: &str, word: &str) -> bool {
    let named = number == "1" || word.ends_with(['s', 'x']) && !AFTER_PART.contains(&word);
    named
        && ![&AFTER_NUMBER, &RANGES, &FRACTIONS, &PURPOSE, &HEDGES]
            .iter()
            .any(|words| words.contains(&word))
        && !changes_a_length(word)
        && !is_a_number(word)
        && Unit::of(word).is_none()
        && collective(word).is_none()
}

/// Whether the words after a length leave it as it is: politeness, what it is
/// for, and what it comes before when it counts from now (`explicit`), or for
/// a `timer` « avant de partir ».
fn says_nothing_more(after: &[&str], explicit: bool, timer: bool) -> bool {
    let is_an_action = |at: usize| {
        after
            .get(at + 1)
            .is_some_and(|next| ACTION_LINKS.contains(next))
    };
    let comes_before =
        |at: usize| BEFORE_WORDS.contains(&after[at]) && (explicit || timer && is_an_action(at));
    let end = (0..after.len())
        .find(|at| PURPOSE.contains(&after[*at]) || comes_before(*at))
        .unwrap_or(after.len());
    // « Dix minutes pour les pâtes, non 12 minutes »
    let another = (end + 1..after.len()).any(|at| {
        let named = NAMING_A_LENGTH.contains(&after[at - 1]) || DAY_PARTS.contains(&after[at - 1]);
        let corrected = is_a_number(after[at])
            && after[..at].iter().any(|word| HEDGES.contains(word))
            || is_a_number(after[at])
                && after.get(at + 1).is_some_and(|word| HEDGES.contains(word));
        corrected || !named && at_the_start(&after[at..]).is_some_and(|sum| !sum.of_the_clock)
    });
    !another
        && (0..end).all(|at| {
            !is_a_number(after[at])
                && !changes_a_length(after[at])
                && !is_a_unit(after, at)
                && collective(after[at]).is_none()
        })
}

/// Whether `said` is a number and nothing else: « dix-huit », and not « dans
/// dix ».
#[must_use]
pub(crate) fn is_bare_number(said: &str) -> bool {
    !says_from_now(said) && read(said, false) == Some(SaidLength::NoUnit)
}

/// Whether `said` holds a word that counts from now: « dans dix minutes », and
/// not « dans la matinée ».
#[must_use]
pub(crate) fn says_from_now(said: &str) -> bool {
    let words = words(said);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    after_from_now(&words).is_some()
}

/// Whether `text` names a timer first: « un minuteur de dix minutes », "ten
/// minute timer", and not « acheter un minuteur ».
#[must_use]
pub(crate) fn names_a_timer(text: &str) -> bool {
    words(text)
        .iter()
        .map(String::as_str)
        .find(|word| !BEFORE_TIMER.contains(word) && Unit::of(word).is_none() && !is_a_number(word))
        .is_some_and(|word| TIMERS.contains(&word))
}
