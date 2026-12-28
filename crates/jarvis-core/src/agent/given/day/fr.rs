//! French words that name tomorrow or the day after, typed in haste too.

/// The next day in French, typed in haste too.
pub(super) const NEXT_DAY: &[&str] = &["demain", "lendemain", "demin"];

/// Words that name the day after by themselves.
pub(super) const DAY_AFTER_TOMORROW: &[&str] = &["surlendemain"];

/// Whether the two words `before` a next day make it the day after.
pub(super) fn puts_off_a_day(before: [&str; 2]) -> bool {
    matches!(before, [_, "après" | "apres" | "aprés"])
}
