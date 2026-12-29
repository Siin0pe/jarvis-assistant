//! The words around a length of time, and what each one says of it.

use super::unit::Unit;
use super::{en, fr};
use crate::heard::heard;

heard! {
    /// Words that say a length counts from now, before it: « dans », « d'ici ».
    pub(crate) FROM_NOW: &'static str;

    /// What follows « dans » or « in » when it says a part of the day.
    pub(crate) DAY_PARTS: &'static str;

    /// Words that make hours a length for a timer: « un minuteur de deux heures ».
    pub(super) LEADS: &'static str;

    /// Words before a length or an hour of the clock, that do not tell which.
    /// After the length, they say what it is for.
    pub(super) PURPOSE: &'static str;

    /// Words that announce an hour of the clock, and a length only when what
    /// follows is not hours: « un minuteur à dix minutes ».
    pub(super) CLOCK: &'static str;

    /// What may follow a length and says it counts from now.
    pub(super) NOW_TAILS: &'static [&'static str];

    /// The names of a timer.
    pub(crate) TIMERS: &'static str;

    /// Words that may stand before the name of a timer: « acheter un minuteur » is
    /// no timer.
    pub(super) BEFORE_TIMER: &'static str;

    /// Words that count a length from an event the model knows: « dix minutes
    /// avant midi ».
    pub(super) FROM_AN_EVENT: &'static str;

    /// Words that change the length beside them, or make it another thing: a
    /// length with one of them is not understood.
    pub(super) ALTERING: &'static str;

    /// Words of an amount that nobody can count.
    pub(super) VAGUE: &'static str;

    /// Lengths that nobody can count, after « dans ».
    pub(super) MOMENTS: &'static str;

    /// Words between the two numbers of a range: « 5 à 10 minutes ».
    pub(super) RANGES: &'static str;

    /// Words before a second number that makes a range with the first: « dix,
    /// voire quinze minutes ».
    pub(super) HEDGES: &'static str;

    /// Words that take back a length for the number after them, wherever it is.
    pub(super) CORRECTING: &'static str;

    /// Words that may follow a number alone: « dix, s'il te plaît ».
    pub(super) AFTER_NUMBER: &'static str;

    /// Words that may follow the unsaid unit of « une heure trente », with those of
    /// [`AFTER_NUMBER`]: another one is what is counted, « 2 heures, 12 invités ».
    pub(super) AFTER_PART: &'static str;

    /// Words of a fraction, which a number may count: « trois quarts ».
    pub(super) FRACTIONS: &'static str;

    /// Words that make a part or several of the length after them: « la moitié
    /// d'une heure ».
    pub(super) MULTIPLES: &'static str;

    /// Words that count a length several times after a number: « 2 fois dix
    /// minutes », and not « encore une fois dans dix minutes ».
    pub(super) TIMES: &'static str;

    /// Words that bound a length: « moins de dix minutes », "more than".
    pub(super) BOUNDS: &'static str;
}

heard! {
    /// « Et », between two lengths.
    pub(super) AND: &'static str;
    /// « Ou », between two lengths.
    pub(super) OR: &'static str;
    /// Words that lead to a length or an end: « à dix minutes », « de cinq à dix ».
    pub(super) REACHES: &'static str;
    /// Words that take back what was said before: « non, quinze minutes ».
    pub(super) NEGATIONS: &'static str;
    /// « De », between a word and what it is of.
    pub(super) OF_LINKS: &'static str;
    /// What a length comes before: « 30 minutes avant ».
    pub(super) BEFORE_WORDS: &'static str;
    /// The units a number alone or a mistyped word is compared with.
    pub(super) PLURAL_UNITS: &'static str;
}

/// Whether `word` is a number in digits, « 1,5 » included.
pub(super) fn is_a_number(word: &str) -> bool {
    word.starts_with(|first: char| first.is_ascii_digit())
}

/// Whether the word at `at` is a unit. A letter alone needs its number: the
/// « s » of « s'il te plaît » is no second.
pub(super) fn is_a_unit(words: &[&str], at: usize) -> bool {
    words.get(at).is_some_and(|word| {
        let counted = || {
            at.checked_sub(1)
                .and_then(|before| words.get(before))
                .is_some_and(|before| is_a_number(before) || VAGUE.contains(before))
        };
        let polite = words.get(at + 1) == Some(&fr::IL);
        Unit::of(word).is_some() && (word.len() > 1 || counted() && !polite)
    })
}
