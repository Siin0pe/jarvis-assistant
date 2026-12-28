//! How an answer announces a step (JAR-527): the phrases of each language
//! (`fr.rs`, `en.rs`), and where they count.

use std::sync::LazyLock;

use super::{en, fr};

macro_rules! both {
    ($name:ident) => {
        pub(super) static $name: LazyLock<Vec<&'static str>> =
            LazyLock::new(|| fr::$name.iter().chain(en::$name).copied().collect());
    };
}

both!(ANNOUNCEMENTS);
both!(AT_A_CLAUSE_START);
both!(LINKS);
both!(TIMES);
both!(NOTHING_TO_CALL);
both!(WAITS_FOR_THE_USER);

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
