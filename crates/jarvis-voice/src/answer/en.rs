//! English exact short answers.

use super::short::ShortAnswer;

/// The exact short answer `word` is, in English: « yes » or « no ».
pub(super) fn of_word(word: &str) -> Option<ShortAnswer> {
    match word {
        "yes" => Some(ShortAnswer::Yes),
        "no" => Some(ShortAnswer::No),
        _ => None,
    }
}
