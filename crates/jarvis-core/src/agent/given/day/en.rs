//! English words that name tomorrow or the day after, typed in haste too.

use super::kind::Day;

/// The next day in English, typed in haste too; with « day after » before it,
/// the word names the day after.
const NEXT_DAY: &[&str] = &["tomorrow", "tmrw"];

/// The day `word` names after the two words `before` it, in English.
pub(super) fn day_of(before: [&str; 2], word: &str) -> Option<Day> {
    if !NEXT_DAY.contains(&word) {
        return None;
    }
    match before {
        ["day", "after"] => Some(Day::AfterTomorrow),
        _ => Some(Day::Tomorrow),
    }
}
