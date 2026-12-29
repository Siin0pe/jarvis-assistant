//! The English words of the day and time a user says.

use icu_locale_core::{Locale, locale};
use text2num::Language;

use super::span::Span;

pub(super) const STARTS: &[&str] = &["until", "after", "before"];

pub(super) const LATER: &[&str] = &["in"];

pub(super) const CORRECTIONS: &[&str] = &["or", "no"];

#[rustfmt::skip]
pub(super) const TIME_WORDS: &[&str] = &[
    "hour", "hours", "second", "seconds", "noon", "midnight", "am", "pm",
];

pub(super) const DIGIT_TIME_UNITS: &[&str] = &["hr", "hrs", "am", "pm"];

pub(super) const HOUR_LEADS: &[&str] = &["at", "around", "past"];

#[rustfmt::skip]
pub(super) const HOUR_WORDS: &[&str] = &[
    "one", "two", "three", "four", "five", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "half", "quarter",
];

pub(super) const CLOCK_PHRASES: &[&[&str]] = &[&["o", "clock"]];

pub(super) const AT_LEADS: &[&str] = &["at"];

pub(super) const NO_HOUR_AFTER_AT: &[&str] = &[];

pub(super) const PURPOSES: &[&str] = &[" for "];

pub(super) const DOTTED_MERIDIEMS: &[&str] = &["a.m", "p.m"];

pub(super) const MERIDIEMS: &[&str] = &["am", "pm"];

pub(super) const NAMED_HOURS: &[&str] = &["noon", "midnight"];

pub(super) const BEFORE_AN_HOUR: &[&str] = &["at", "by", "until"];

pub(super) const COUNTED: &[&str] = &["within", "before", "after", "from"];

pub(super) const FEASTS: &[&str] = &["christmas", "easter"];

pub(super) const HOUR_ANNOUNCERS: &[&str] = &["at", "around", "by"];

#[rustfmt::skip]
pub(super) const CLOCK_NUMBERS: &[&str] = &[
    "one", "two", "three", "four", "five", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "half", "quarter",
];

pub(super) const PARTS_NAMED_AFTER: &[&str] = &[];

pub(super) const DATE_LEADS: &[(&str, &[&str])] = &[("in", &["the"])];

pub(super) const HOUR_SIGNS: &[&str] = &["am", "pm"];

pub(super) const ORDINAL_ENDINGS: &[&str] = &["st", "nd", "rd", "th"];

pub(super) const WEEKDAY_LEADS: &[&str] = &["on", "this", "next", "for"];

/// The words from here on are folded.
pub(super) const BEFORE_A_DAY: &[&str] = &["for", "to", "on", "the"];

pub(super) const THE: &[&str] = &["the"];

pub(super) const AFTER_A_DAY: &[&str] = &["morning", "afternoon", "evening", "please"];

#[rustfmt::skip]
pub(super) const PARTS_OF_A_DAY: &[&[&str]] = &[
    &["in", "the", "morning"], &["in", "the", "afternoon"], &["in", "the", "evening"],
    &["in", "the", "night"], &["in", "the", "early"], &["in", "the", "late"],
];

pub(super) const YESTERDAY: &[&str] = &["yesterday"];

pub(super) const A_DAY_LATER: &[&[&str]] = &[&["day", "after"]];

pub(super) const A_DAY_EARLIER: &[&[&str]] = &[&["day", "before"]];

pub(super) const FROM_TODAY: &[&str] = &["in"];

#[rustfmt::skip]
pub(super) const SPANS: &[(&str, Span)] = &[
    ("day", Span::Days), ("days", Span::Days), ("week", Span::Weeks), ("weeks", Span::Weeks),
    ("month", Span::Months), ("months", Span::Months), ("year", Span::Years),
    ("years", Span::Years),
];

pub(super) const ONE: &[&str] = &["a", "one"];

pub(super) const OF_A_MONTH: &[&str] = &["of"];

pub(super) const TYPED_MONTHS: &[(&str, i8)] = &[];

pub(super) const LOCALES: &[Locale] = &[locale!("en")];

pub(super) const NUMBERS: &[fn() -> Language] = &[Language::english];

pub(super) const HOUR_GOES_ON: &[&str] = &["am", "pm", "m", "p", "o", "clock", "past"];

pub(super) const HOUR_LEADS_ON: &[&str] = &["at", "around", "in", "the", "to"];

#[rustfmt::skip]
pub(super) const HOUR_REST: &[&str] = &[
    "thirty", "fifteen", "forty", "fifty", "noon", "midnight", "morning", "afternoon", "evening",
    "sharp",
];

pub(super) const REMINDS: &[[&str; 2]] = &[["remind", "me"]];

pub(super) const PARTS_OF_AN_HOUR: &[&str] = &["half", "quarter"];

pub(super) const AT: &[&str] = &["at", "around"];

pub(super) const NOON: &[&str] = &["noon"];

pub(super) const HOURS: &[&str] = &[];
