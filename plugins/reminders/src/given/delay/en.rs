//! English words the rules of a delay read: its unit, and the questions and
//! answers about its length.

/// What follows « at » when it announces no hour: « at the moment ».
pub(super) const NO_HOUR: &[&str] = &["the"];

/// Hours of the clock with a name of their own.
pub(super) const NAMED_HOURS: &[&str] = &["noon", "midnight"];

/// Words before an hour of the clock.
pub(super) const CLOCK_LEADS: &[&str] = &["at", "around", "until"];

/// Parts of an hour, which the model may write in minutes.
pub(super) const PARTS: &[&str] = &["quarter", "quarters", "half"];

/// Questions whose answer is a whole length from now.
const WHOLE_QUESTIONS: &[&str] = &[
    "to how long",
    "new length",
    "in total",
    "should it last",
    "should it be",
    "in how",
];

/// Whether `question`, lower case, asks for the whole new length.
pub(super) fn asks_for_a_whole(question: &str) -> bool {
    WHOLE_QUESTIONS.iter().any(|asked| question.contains(asked))
}

/// Whether `question`, lower case, asks how much to add or take off.
pub(super) fn asks_how_much(question: &str) -> bool {
    ["how much", "how many", "how long"]
        .iter()
        .any(|asked| question.contains(asked))
        || question.starts_with("by ")
}

/// Whether `word` gives where the length ends up.
pub(super) fn reaches(word: &str) -> bool {
    ["to", "in"].contains(&word)
}
