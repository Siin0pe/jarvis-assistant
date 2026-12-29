//! Names as the user says them, and the closest ones.

use jarvis_spoken::spoken;

/// Closest names given at most when nothing has the name asked.
pub(crate) const NEAR_MAX: usize = 5;

/// Letters two words must start with alike to be close.
const SHARED_START: usize = 4;

/// Those of `names` with a word that starts like a word of `wanted`
/// (its first [`SHARED_START`] letters), at most [`NEAR_MAX`], sorted.
pub(crate) fn near<'a>(names: impl Iterator<Item = &'a str>, wanted: &str) -> Vec<String> {
    let words: Vec<&str> = wanted
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| word.chars().count() >= SHARED_START)
        .collect();
    let mut names: Vec<String> = names
        .filter(|name| {
            let candidate = spoken(name);
            words.iter().any(|word| {
                candidate
                    .split(|letter: char| !letter.is_alphanumeric())
                    .any(|part| shared_start(part, word) >= SHARED_START)
            })
        })
        .map(ToOwned::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names.truncate(NEAR_MAX);
    names
}

/// How many letters `a` and `b` start with alike.
fn shared_start(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}
