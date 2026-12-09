//! A session's preview as the history searches it (`history.list`, EF-15):
//! NFC, then lowercase, so that a query finds its preview whatever the case
//! of its letters. SQLite's `LIKE` folds A to Z alone (JAR-245).

use unicode_normalization::UnicodeNormalization;

/// `text` in the form `history.list` stores and searches the preview in: the
/// same characters in NFC, every letter lowercased.
pub(super) fn folded(text: &str) -> String {
    text.nfc().collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_the_case_of_every_letter_and_composes_them() {
        assert_eq!(folded("MÉTÉO à Lyon"), "météo à lyon");
        assert_eq!(folded("Écrire"), "écrire");
        assert_eq!(folded("e\u{301}crire"), "écrire");
        assert_eq!(folded(""), "");
    }
}
