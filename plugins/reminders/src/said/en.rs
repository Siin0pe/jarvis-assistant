//! The English words of the day and time a user says.

use jiff::civil::Weekday;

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

#[rustfmt::skip]
pub(super) const WEEKDAYS: &[(&str, Weekday)] = &[
    ("monday", Weekday::Monday), ("tuesday", Weekday::Tuesday), ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday), ("friday", Weekday::Friday), ("saturday", Weekday::Saturday),
    ("sunday", Weekday::Sunday),
];

pub(super) const WEEKDAY_LEADS: &[&str] = &["on", "this", "next", "for"];
