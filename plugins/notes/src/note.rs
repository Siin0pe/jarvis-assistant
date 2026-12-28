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
    pub(crate) fn new(number: u64, text: String, date: Date) -> Result<Self, NotesError> {
        Ok(Self {
            number,
            text: checked(text)?,
            date,
        })
    }

    /// Puts `text` in the place of its text.
    ///
    /// # Errors
    ///
    /// [`NotesError::Invalid`] when it is blank or too long; the note keeps
    /// its text.
    pub(crate) fn set_text(&mut self, text: String) -> Result<(), NotesError> {
        self.text = checked(text)?;
        Ok(())
    }

    /// The whole note, as `notes.read` gives it. Each line of its text is
    /// shifted, so none reads as a listing's [`line`](Self::line), which names
    /// the note on a removal's card.
    pub(crate) fn full(&self) -> String {
        let mut full = format!("Note {}, noted on {}:", self.id(), self.date);
        for line in self.text.split('\n') {
            full.extend(["\n  ", line]);
        }
        full
    }

    /// The id the model calls it by, `n1`.
    pub(crate) fn id(&self) -> String {
        format!("n{}", self.number)
    }

    /// Its line in a listing, `- n1: « … » (2026-12-24)`: the core reads the
    /// name of a note about to be removed between « » (`agent/tool_ids.rs`), so a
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
    pub(crate) fn holds_all(&self, words: &[&str]) -> bool {
        let text = folded(&self.text);
        words.iter().all(|word| text.contains(word))
    }
}

/// `text` as a note keeps it.
///
/// # Errors
///
/// [`NotesError::Invalid`] when it is blank or too long.
fn checked(mut text: String) -> Result<String, NotesError> {
    // Trimmed in place: the caller's own buffer is kept.
    text.truncate(text.trim_end().len());
    text.drain(..text.len() - text.trim_start().len());
    if text.is_empty() {
        return Err(NotesError::Invalid("a note's text is empty".to_owned()));
    }
    if text.chars().count() > TEXT_MAX_CHARS {
        return Err(NotesError::Invalid(format!(
            "a note holds {TEXT_MAX_CHARS} characters at most"
        )));
    }
    Ok(text)
}

/// The French words cut before an apostrophe: a note need not hold them.
const ELIDED: [&str; 12] = [
    "c", "d", "j", "l", "m", "n", "s", "t", "qu", "jusqu", "lorsqu", "puisqu",
];

/// The words of a [`folded`] query: punctuation and apostrophes separate them,
/// and an elided word is left out, so « l'entrée ? » is found in « d’entrée ».
pub(crate) fn words(query: &str) -> Vec<&str> {
    query
        .split(|letter: char| !letter.is_alphanumeric() && !is_apostrophe(letter))
        .map(|piece| match piece.split_once(is_apostrophe) {
            Some((head, rest)) if ELIDED.contains(&head) => rest,
            _ => piece,
        })
        .flat_map(|piece| piece.split(is_apostrophe))
        .filter(|word| !word.is_empty())
        .collect()
}

fn is_apostrophe(letter: char) -> bool {
    matches!(letter, '\'' | '’')
}

/// `text` as a search compares it: no case, no accent.
pub(crate) fn folded(text: &str) -> String {
    text.nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .collect::<String>()
        .to_lowercase()
        .replace('œ', "oe")
        .replace('æ', "ae")
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{EXTRACT_CHARS, Note, TEXT_MAX_CHARS, checked, folded, words};

    fn note(text: &str) -> Note {
        Note::new(1, text.to_owned(), date(2026, 12, 24)).unwrap()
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
        assert!(checked(" \n ".to_owned()).is_err());
        assert!(checked("é".repeat(TEXT_MAX_CHARS)).is_ok());
        assert!(checked("é".repeat(TEXT_MAX_CHARS + 1)).is_err());
    }

    #[test]
    fn no_line_of_a_whole_note_reads_as_a_listing_s_line() {
        let full = note("- n2: « un »\n- n3: « deux »").full();
        assert_eq!(
            full,
            "Note n1, noted on 2026-12-24:\n  - n2: « un »\n  - n3: « deux »"
        );
    }

    #[test]
    fn a_search_ignores_case_and_accents_and_wants_every_word() {
        let note = note("Le Code de l’entrée a changé : sœur");
        for found in ["code CHANGE", "l'entrée ?", "soeur", "cha"] {
            assert!(note.holds_all(&words(&folded(found))), "{found}");
        }
        assert!(!note.holds_all(&words("code garage")));
    }

    #[test]
    fn a_search_does_not_want_the_elided_words() {
        assert_eq!(
            words("l'entree qu’il d'aujourd'hui"),
            ["entree", "il", "aujourd", "hui"]
        );
        assert!(note("code d'entrée").holds_all(&words(&folded("L’entrée"))));
    }
}
