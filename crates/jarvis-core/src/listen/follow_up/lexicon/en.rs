//! English words the follow-up rule reads, folded as the direct commands
//! fold them: lower case, without accents, apostrophes written `'`.

/// English has no second person singular pronoun for this rule.
pub(super) const YOU: &[&str] = &[];

/// The verbs before « you » that ask Jarvis something: « can you »,
/// « could you », « do you ».
pub(super) const ASKS_YOU: &[&str] = &[
    "can", "could", "would", "will", "do", "did", "are", "have", "should",
];

/// The words of a request said politely.
pub(super) const PLEASE: &[&str] = &["please"];

/// The words that may come before a request's verb at the head of a reply:
/// « and then send it ».
pub(super) const FILLERS: &[&str] = &[
    "and", "then", "now", "yes", "no", "so", "also", "well", "great", "thanks", "right", "ok",
    "okay",
];

/// Sounds a recognizer writes for a hesitation, a breath or a noise of the
/// room: never a request on their own.
pub(super) const SOUNDS: &[&str] = &["uh", "um", "huh", "mm"];

/// The verbs a request to Jarvis starts with, in the imperative said to one
/// person (« send it to Paul »).
pub(super) const IMPERATIVES: &[&str] = &[
    "add",
    "call",
    "cancel",
    "check",
    "close",
    "create",
    "delete",
    "describe",
    "explain",
    "find",
    "give",
    "list",
    "make",
    "open",
    "play",
    "put",
    "read",
    "remind",
    "remove",
    "repeat",
    "search",
    "send",
    "set",
    "show",
    "start",
    "summarize",
    "tell",
    "translate",
    "turn",
    "write",
];

/// Words of five letters or more that any talk holds, whatever its subject:
/// two sentences that share only these share no subject.
pub(super) const COMMON: &[&str] = &[
    "about", "after", "again", "because", "before", "being", "could", "every", "going", "hello",
    "never", "other", "people", "really", "right", "should", "still", "thanks", "their", "there",
    "these", "thing", "things", "think", "those", "today", "where", "which", "would",
];
