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
