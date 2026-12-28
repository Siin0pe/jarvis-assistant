//! English words that name tomorrow or the day after, typed in haste too.

/// The next day in English, typed in haste too.
pub(super) const NEXT_DAY: &[&str] = &["tomorrow", "tmrw"];

/// No English word alone names the day after.
pub(super) const DAY_AFTER_TOMORROW: &[&str] = &[];

/// Whether the two words `before` a next day make it the day after.
pub(super) fn puts_off_a_day(before: [&str; 2]) -> bool {
    before == ["day", "after"]
}
