//! English words the length rule reads in a question or an answer.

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
