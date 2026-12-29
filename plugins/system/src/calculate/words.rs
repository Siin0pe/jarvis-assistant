//! The words the model writes in a calculation, and the symbols `calculette`
//! reads: it knows no language, only the SI, ISO and UCUM ones.

use std::sync::LazyLock;

mod en;
mod fr;

/// The words of every language: the longest one found is read, whatever its
/// place in the list.
pub(super) static WORDS: LazyLock<Vec<(&str, &str)>> =
    LazyLock::new(|| [en::WORDS, fr::WORDS].concat());
