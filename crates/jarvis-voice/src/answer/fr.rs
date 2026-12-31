//! French exact short answers.

use super::short::ShortAnswer;

/// The exact short answer `word` is, in French: « oui » or « non ».
pub(super) fn of_word(word: &str) -> Option<ShortAnswer> {
    match word {
        "oui" => Some(ShortAnswer::Yes),
        "non" => Some(ShortAnswer::No),
        _ => None,
    }
}
