//! What the languages share when spelling numbers: the gender a number may
//! agree with and the call to `num2words`.

use num2words::Num2Words;

/// The gender a number agrees with: « une heure », « vingt et une pages ».
/// English numbers have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gender {
    Masculine,
    Feminine,
}

/// `n` in words, built by `build` from a `num2words` builder in `language`.
/// A number past `u64` spells nothing: the caller keeps its digits.
pub(super) fn spelled(
    n: u64,
    language: num2words::Lang,
    build: impl FnOnce(Num2Words) -> Num2Words,
) -> Option<String> {
    build(Num2Words::new(n).lang(language)).to_words().ok()
}
