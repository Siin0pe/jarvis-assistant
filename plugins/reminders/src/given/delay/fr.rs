//! French words the rules of a delay read: its unit, and the questions and
//! answers about its length.

/// What follows « à » when it announces no hour: « à partir de maintenant ».
pub(super) const NO_HOUR: &[&str] = &["la", "le", "les", "l", "partir", "compter"];

/// Hours of the clock with a name of their own.
pub(super) const NAMED_HOURS: &[&str] = &["midi", "minuit"];

/// Words before an hour of the clock.
pub(super) const CLOCK_LEADS: &[&str] = &["à", "vers"];

/// Parts of an hour, which the model may write in minutes.
pub(super) const PARTS: &[&str] = &["quart", "quarts", "demi", "demie"];

/// Questions whose answer is a whole length from now.
const WHOLE_QUESTIONS: &[&str] = &[
    "à combien",
    "jusqu",
    "nouvelle durée",
    "durée totale",
    "au total",
    "en tout",
    "dans combien",
    "doit-il durer",
    "qu'il dure",
];

/// Whether `question`, lower case, asks for the whole new length.
pub(super) fn asks_for_a_whole(question: &str) -> bool {
    WHOLE_QUESTIONS.iter().any(|asked| question.contains(asked))
}

/// Whether `question`, lower case, asks how much to add or take off.
pub(super) fn asks_how_much(question: &str) -> bool {
    question.contains("combien")
        || ["de ", "d'", "d\u{2019}"]
            .iter()
            .any(|start| question.starts_with(start))
}

/// Whether `word` gives where the length ends up.
pub(super) fn reaches(word: &str) -> bool {
    ["à", "a", "dans"].contains(&word)
}
