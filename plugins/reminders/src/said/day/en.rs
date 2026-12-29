//! English words that name tomorrow or the day after, typed in haste too.

/// Tomorrow in English, typed in haste too.
pub(super) const TOMORROW: &[&str] = &["tomorrow", "tmrw"];

/// No English word alone names the day after another one.
pub(super) const NEXT_DAY: &[&str] = &[];

/// No English word alone names the day after.
pub(super) const DAY_AFTER_TOMORROW: &[&str] = &[];

/// Lengths in days, "two days before".
pub(super) const SPANS: &[&str] = &["day", "days", "week", "weeks", "month", "months"];

/// Whether `after`, the words after such a length, count it from another day,
/// and not from today: "the day after tomorrow".
pub(super) fn counts_from_another(after: &[&str]) -> bool {
    match after {
        ["before" | "after", next, ..] => !TOMORROW.contains(next) && *next != "yesterday",
        ["before" | "after" | "earlier" | "later", ..] => true,
        _ => false,
    }
}

/// Whether the two words `before` a next day make it the day after.
pub(super) fn puts_off_a_day(before: [&str; 2]) -> bool {
    before == ["day", "after"]
}

#[rustfmt::skip]
pub(super) const DAY_WORDS: &[&str] = &[
    "today", "tomorrow", "day", "days", "week", "weeks", "weekend", "weekends", "weekday",
    "weekdays", "month", "months", "year", "years", "monday", "mondays", "tuesday", "tuesdays",
    "wednesday", "wednesdays", "thursday", "thursdays", "friday", "fridays", "saturday",
    "saturdays", "sunday", "sundays", "january", "february", "march", "april", "may", "june",
    "july", "august", "september", "october", "november", "december",
];

#[rustfmt::skip]
pub(super) const OTHER_TIMES: &[&str] = &[
    "morning", "noon", "afternoon", "evening", "night", "tonight", "midnight", "christmas", "next",
    "later",
];

pub(super) const EACH: &[&str] = &["every", "each"];

pub(super) const A_YEAR: &[&[&str]] = &[];

pub(super) const THIS_DAY: &[(&str, &str)] = &[];

pub(super) const TODAY: &[&str] = &["today"];
