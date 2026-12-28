//! French words that name tomorrow or the day after, typed in haste too.

use super::kind::Day;

/// The next day in French, typed in haste too; with « après » before it, the
/// word names the day after.
const NEXT_DAY: &[&str] = &["demain", "lendemain", "demin"];

/// The day `word` names after the two words `before` it, in French.
pub(super) fn day_of(before: [&str; 2], word: &str) -> Option<Day> {
    if word == "surlendemain" {
        return Some(Day::AfterTomorrow);
    }
    if !NEXT_DAY.contains(&word) {
        return None;
    }
    match before {
        [_, "après" | "apres" | "aprés"] => Some(Day::AfterTomorrow),
        _ => Some(Day::Tomorrow),
    }
}
