//! The other systems' rules: a `:` is an ordinary character in a bare name, and
//! a rename that changes only the case gets no exception.

/// Whether a rename to the same name in another case goes through: not on a
/// volume that ignores case, where Linux's `RENAME_NOREPLACE` finds the target.
/// A volume that tells case apart never asks.
pub(super) const CASE_ONLY_RENAME: bool = false;

/// Whether `text` is refused as a bare name here: never for a `:`.
pub(super) const fn refuses(_text: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::refuses;

    #[test]
    fn a_colon_is_an_ordinary_character() {
        assert!(!refuses("notes.txt:stream"));
    }
}
