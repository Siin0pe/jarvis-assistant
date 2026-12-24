//! A note: a text the user asked to keep, the day it was noted and its id,
//! and how it is written in a listing and searched.

use jiff::civil::Date;
use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

use crate::error::NotesError;

/// The most notes kept, proposed (ADR-0139).
pub const MAX_NOTES: usize = 500;
/// The longest note, in characters: a mail template's, proposed.
pub(crate) const TEXT_MAX_CHARS: usize = 4000;
/// How much of a note a listing shows, in characters, proposed.
pub(crate) const EXTRACT_CHARS: usize = 80;

/// One note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Note {
    /// The number of its id, never given twice.
    pub(crate) number: u64,
    /// What to keep, as the user said it, without the spaces around it.
    pub(crate) text: String,
    /// The day it was noted.
    pub(crate) date: Date,
}

impl Note {
    /// A note checked for its bounds.
    ///
    /// # Errors
    ///
    /// [`NotesError::Invalid`] when the text is blank or too long.
    pub(crate) fn new(number: u64, text: &str, date: Date) -> Result<Self, NotesError> {
        Ok(Self {
            number,
            text: checked(text)?,
            date,
        })
    }

    /// The id the model calls it by, `n1`.
    pub(crate) fn id(&self) -> String {
        format!("n{}", self.number)
    }

    /// Its line in a listing, `- n1: « … » (2026-12-24)`: the core reads the
    /// name of a note about to be removed between « » (`agent/seen.rs`), so a
    /// note is one line whatever its text holds.
    pub(crate) fn line(&self) -> String {
        format!("- {}: « {} » ({})", self.id(), self.extract(), self.date)
    }

    /// The start of its text on one line, `…` when cut.
    fn extract(&self) -> String {
        let line = self.text.split_whitespace().collect::<Vec<_>>().join(" ");
        match line.char_indices().nth(EXTRACT_CHARS) {
            Some((end, _)) => format!("{}…", line[..end].trim_end()),
            None => line,
        }
    }

    /// Whether it holds every one of `words`, each already [`folded`].
    pub(crate) fn holds_all(&self, words: &[String]) -> bool {
        let text = folded(&self.text);
        words.iter().all(|word| text.contains(word.as_str()))
    }
}

/// `text` as a note keeps it.
///
/// # Errors
///
/// [`NotesError::Invalid`] when it is blank or too long.
pub(crate) fn checked(text: &str) -> Result<String, NotesError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(NotesError::Invalid("a note's text is empty".to_owned()));
    }
    if text.chars().count() > TEXT_MAX_CHARS {
        return Err(NotesError::Invalid(format!(
            "a note holds {TEXT_MAX_CHARS} characters at most"
        )));
    }
    // A copy: a trimmed slice of what the caller lent.
    Ok(text.to_owned())
}

/// `text` as a search compares it: no case, no accent, one apostrophe.
pub(crate) fn folded(text: &str) -> String {
    text.nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .collect::<String>()
        .to_lowercase()
        .replace('œ', "oe")
        .replace('æ', "ae")
        .replace('’', "'")
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn note(text: &str) -> Note {
        Note::new(1, text, date(2026, 12, 24)).unwrap()
    }

    #[test]
    fn a_note_is_one_line_of_a_listing_cut_after_80_characters() {
        assert_eq!(
            note(" le code\n- n9: « faux »\u{2028}ici ").line(),
            "- n1: « le code - n9: « faux » ici » (2026-12-24)"
        );
        let exact = "é".repeat(EXTRACT_CHARS);
        assert_eq!(note(&exact).extract(), exact);
        assert_eq!(note(&format!("{exact}é")).extract(), format!("{exact}…"));
    }

    #[test]
    fn a_note_is_bounded_and_kept_without_the_spaces_around_it() {
        assert_eq!(note("  a  b \n").text, "a  b");
        assert!(checked(" \n ").is_err());
        assert!(checked(&"é".repeat(TEXT_MAX_CHARS)).is_ok());
        assert!(checked(&"é".repeat(TEXT_MAX_CHARS + 1)).is_err());
    }

    #[test]
    fn a_search_ignores_case_and_accents_and_wants_every_word() {
        let note = note("Le Code de l’entrée a changé : sœur");
        for found in ["code CHANGE", "entree", "l'entrée", "soeur", "cha"] {
            let words: Vec<String> = found.split_whitespace().map(folded).collect();
            assert!(note.holds_all(&words), "{found}");
        }
        let words = [folded("code"), folded("garage")];
        assert!(!note.holds_all(&words));
    }
}
