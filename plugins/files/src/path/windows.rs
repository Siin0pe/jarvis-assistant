//! Windows' rules: a `:` is refused in a bare name, since it separates a drive
//! or names an alternate data stream, so a name holding one is a path; and a
//! rename may change only the case.

/// Whether a rename to the same name in another case goes through: it does,
/// the exclusive rename (`MoveFileExW`) takes the source for no other file.
pub(super) const CASE_ONLY_RENAME: bool = true;

/// Whether `text` is refused as a bare name here: it holds a `:`.
pub(super) fn refuses(text: &str) -> bool {
    text.contains(':')
}

#[cfg(test)]
mod tests {
    use super::refuses;

    #[test]
    fn a_colon_makes_a_name_a_path() {
        assert!(refuses("C:notes.txt"));
        assert!(refuses("notes.txt:stream"));
        assert!(!refuses("notes.txt"));
    }
}
