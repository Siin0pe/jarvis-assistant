//! The words that make a timer longer or shorter, and those that give its
//! whole length.

use super::neutral::is_neutral;
use super::vocabulary::TIMERS;
use super::{en, fr};
use crate::heard::heard;

heard! {
    /// How a word that adds time starts, whatever its ending.
    ADDING: &'static str;

    /// How a word that takes time off, or cancels the timer itself, starts.
    REMOVING: &'static str;

    /// How another word that makes a timer longer or shorter starts.
    RESIZING: &'static str;

    /// Whole words that do so.
    RESIZERS: &'static str;

    /// Words right before a whole new length: « à dix minutes », « dans dix
    /// minutes ».
    REACHING: &'static str;

    /// Words that set a timer, and so give its whole length.
    pub(super) SETTING: &'static str;

    /// Words that tie a length to what comes before it: « prolonge de dix ».
    pub(super) TYING: &'static str;

    /// Words between « ajoute » and « minuteur » when the timer is there already.
    EXISTING: &'static str;
}

heard! {
    /// The whole verb that adds one more.
    ADD: &'static str;
    /// Articles of a timer cancelled: « enlève le minuteur ».
    CANCELLED_ARTICLES: &'static str;
    /// What stands before a verb that tells what was done: « j'ai rajouté ».
    HAVING: &'static str;
    /// Verbs that may cancel a timer: « coupe le minuteur ».
    CANCELLING: &'static str;
}

/// Whether `word` makes a timer longer or shorter.
pub(super) fn is_resizing(word: &str) -> bool {
    RESIZERS.contains(&word)
        || [&ADDING, &REMOVING, &RESIZING]
            .iter()
            .any(|starts| starts.iter().any(|start| word.starts_with(start)))
}

/// Whether `words` make a timer longer or shorter, and not « ajoute un
/// minuteur », which is one more, « enlève le minuteur », which cancels it, or
/// « j'ai rajouté des pâtes », which tells why.
pub(super) fn resizes(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        let starts = |starts: &[&str]| starts.iter().any(|start| word.starts_with(start));
        let after = &words[at + 1..];
        let adds = ADD.contains(word) || starts(&ADDING);
        let one_more = adds
            && after
                .iter()
                .position(|word| TIMERS.contains(word))
                .is_some_and(|timer| !after[..timer].iter().any(|word| EXISTING.contains(word)));
        let cancels = starts(&REMOVING)
            && matches!(after, [article, timer, ..]
                if CANCELLED_ARTICLES.contains(article)
                    && TIMERS.contains(timer));
        let told = at > 0 && HAVING.contains(&words[at - 1]);
        is_resizing(word) && !one_more && !cancels && !told
    })
}

heard! {
    /// How a word that takes time off, beside those of [`REMOVING`], starts.
    TAKING_OFF: &'static str;
}

/// Whether `verb`, which makes a timer longer or shorter, takes time off.
pub(super) fn takes_off(verb: &str) -> bool {
    [&REMOVING, &TAKING_OFF]
        .iter()
        .any(|starts| starts.iter().any(|start| verb.starts_with(start)))
}

heard! {
    /// How a word that changes a length, and no hour, starts.
    LENGTHENING: &'static str;
}

/// Whether `verb` may cancel the timer named after it: « coupe le minuteur ».
pub(super) fn cancels(verb: &str) -> bool {
    CANCELLING.contains(&verb)
}

/// Whether `verb` makes a timer longer, and moves nothing to an hour.
pub(super) fn lengthens(verb: &str) -> bool {
    LENGTHENING.iter().any(|start| verb.starts_with(start))
}

/// Whether what follows `verb` is an amount, never an hour of the clock:
/// « rajoute deux heures », and not « décale-le, neuf heures ».
pub(super) fn only_adds_or_removes(verb: &str) -> bool {
    ADD.contains(&verb)
        || [&ADDING, &REMOVING]
            .iter()
            .any(|starts| starts.iter().any(|start| verb.starts_with(start)))
}

/// Whether the words before a length make it a whole one: « mets-le à », « en
/// fait mets plutôt ».
pub(super) fn is_whole(before: &[&str]) -> bool {
    // « Ajoute au minuteur cinq minutes », "add to the timer five minutes"
    let mut timer = false;
    for word in before.iter().rev() {
        if SETTING.contains(word) || REACHING.contains(word) && !timer {
            return true;
        }
        if TYING.contains(word) || !is_neutral(word) {
            return false;
        }
        timer |= TIMERS.contains(word);
    }
    false
}
