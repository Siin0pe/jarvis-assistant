//! How an answer announces a step (JAR-527): the phrases, French then
//! English, lowercase with a straight apostrophe, and where they count. A
//! leaf the claim rules import.

/// How an answer says what it is about to do.
pub(super) const ANNOUNCEMENTS: &[&str] = &[
    "je vais ",
    "j'essaie de ",
    "j'essaie d'",
    "laisse-moi ",
    "je regarde ",
    "i will ",
    "i'll ",
    "i'm going to ",
    "let me ",
];

/// Those that announce only where a clause opens: elsewhere the same words
/// tell something else ("the page doesn't let me see it").
const AT_A_CLAUSE_START: &[&str] = &["laisse-moi ", "je regarde ", "let me "];

/// Words that may open a clause before one of those (« alors je regarde »,
/// "now let me check").
pub(super) const LINKS: &[&str] = &[
    "alors",
    "donc",
    "et",
    "maintenant",
    "ok",
    "puis",
    "and",
    "but",
    "now",
    "so",
    "then",
];

/// Words that make an announcement tell when, not what comes next (« quand
/// je regarde ton écran, … »).
const TIMES: &[&str] = &["quand", "lorsque", "when", "while"];

/// Whether `pattern`, one of the `ANNOUNCEMENTS`, announces a step after the
/// words `before` it in its sentence.
pub(super) fn announces_after(before: &str, pattern: &str) -> bool {
    let before = before.trim_end();
    let word = before
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default();
    let opens = word.is_empty() || LINKS.contains(&word);
    !TIMES.contains(&word) && (opens || !AT_A_CLAUSE_START.contains(&pattern))
}

/// What « je vais » announces, after a tool ran, that asks for no other one.
pub(super) const NOTHING_TO_CALL: &[&str] = &[
    "attendre",
    "avoir besoin",
    "devoir",
    "essayer de te répondre",
    "essayer de t'expliquer",
    "essayer de t'aider",
    "essayer d'être",
    "être",
    "garder",
    "laisser",
    "m'arrêter là",
    "rester",
    "te laisser",
    "be",
    "have to",
    "keep",
    "leave",
    "let you",
    "need",
    "stop there",
    "try to be",
    "wait",
];

/// What makes an announcement wait for the user's answer (« dis-moi laquelle
/// et je vais l'ouvrir »).
pub(super) const WAITS_FOR_THE_USER: &[&str] = &[
    "dis-moi",
    "dis moi",
    "si tu ",
    "quand tu ",
    "dès que tu ",
    "tell me",
    "let me know",
    "if you ",
    "once you ",
    "when you ",
];
