//! The words known to leave a length as it is: a request, politeness, what is
//! cooked. Any other word beside a length makes it not understood.

use super::vocabulary::{AFTER_NUMBER, LEADS, PURPOSE, TIMERS};
use super::{en, fr};
use crate::heard::heard;

heard! {
    /// Words that leave the length beside them as it is. Any other word there may
    /// change it, so that the length is not understood.
    NEUTRAL: &'static str;

    /// Words that start what a length is for, or where: « dix minutes au four ».
    INTRODUCING: &'static str;
}

/// Whether `word` leaves the length beside it as it is.
pub(super) fn is_neutral(word: &str) -> bool {
    [&NEUTRAL, &AFTER_NUMBER, &TIMERS, &LEADS]
        .iter()
        .any(|words| words.contains(&word))
}

/// Whether the words after a length are understood, up to what it is for.
pub(super) fn are_neutral(after: &[&str]) -> bool {
    after
        .iter()
        .take_while(|word| !INTRODUCING.contains(word) && !PURPOSE.contains(word))
        .all(|word| is_neutral(word))
}
