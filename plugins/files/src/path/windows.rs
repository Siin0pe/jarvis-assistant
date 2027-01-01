//! Windows' rules: a `:` is refused in a bare name, since it separates a drive
//! or names an alternate data stream, so a name holding one is a path; and a
//! rename may change only the case.

use super::contract::NameRules;

pub(super) struct SystemNames;

impl NameRules for SystemNames {
    /// It does: the exclusive rename (`MoveFileExW`) takes the source for no
    /// other file.
    const CASE_ONLY_RENAME: bool = true;

    /// A `:` is refused.
    fn refuses(text: &str) -> bool {
        text.contains(':')
    }
}

#[cfg(test)]
mod tests {
    use super::{NameRules as _, SystemNames};

    #[test]
    fn a_colon_makes_a_name_a_path() {
        assert!(SystemNames::refuses("C:notes.txt"));
        assert!(SystemNames::refuses("notes.txt:stream"));
        assert!(!SystemNames::refuses("notes.txt"));
    }
}
