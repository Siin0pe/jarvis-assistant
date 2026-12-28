//! How the unfinished rule cuts and compares the last word of a text.

/// The typewriter's apostrophe and the typographic one.
pub(super) fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’')
}

/// The last word of `text` that holds a letter or a digit; an apostrophe
/// stays in its word: « parle-m'en » ends on « m'en », not on « en ».
pub(super) fn last_word(text: &str) -> Option<&str> {
    text.split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .rfind(|word| word.contains(char::is_alphanumeric))
}

/// Whether `last`, case and apostrophe folded, is one of `words`.
pub(super) fn is_one_of(words: &[&str], last: &str) -> bool {
    let last = last
        .chars()
        .map(|c| if is_apostrophe(c) { '\'' } else { c })
        .flat_map(char::to_lowercase);
    words.iter().any(|word| last.clone().eq(word.chars()))
}
