//! The plugin's record: the user's notes, kept in `notes.json`
//! (`book/file.rs`).

use jiff::civil::Date;

use crate::error::NotesError;
use crate::note::{MAX_NOTES, Note, folded};

mod file;

/// The notes, in the order they were taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Book {
    /// The number of the next note: kept in the file, so the id of a removed
    /// note is never given again.
    next: u64,
    notes: Vec<Note>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            next: 1,
            notes: Vec::new(),
        }
    }
}

impl Book {
    /// Adds a note of `text`, noted on `date`.
    ///
    /// # Errors
    ///
    /// [`NotesError::Invalid`] when the text is out of its bounds or the
    /// notes are full.
    pub(crate) fn add(&mut self, text: String, date: Date) -> Result<&Note, NotesError> {
        if self.notes.len() >= MAX_NOTES {
            return Err(NotesError::Invalid(format!(
                "{MAX_NOTES} notes are kept at most"
            )));
        }
        let note = Note::new(self.next, text, date)?;
        self.next = self
            .next
            .checked_add(1)
            .ok_or_else(|| NotesError::Invalid("no note id is left".to_owned()))?;
        self.notes.push(note);
        Ok(&self.notes[self.notes.len() - 1])
    }

    /// Puts `text` in the place of the note `id`'s, which keeps its day.
    ///
    /// # Errors
    ///
    /// [`NotesError::Invalid`] when no note has that id or the text is out of
    /// its bounds.
    pub(crate) fn replace(&mut self, id: &str, text: String) -> Result<&Note, NotesError> {
        let index = self.index(id)?;
        self.notes[index].set_text(text)?;
        Ok(&self.notes[index])
    }

    /// Removes the note `id`.
    ///
    /// # Errors
    ///
    /// [`NotesError::Invalid`] when no note has that id.
    pub(crate) fn remove(&mut self, id: &str) -> Result<Note, NotesError> {
        let index = self.index(id)?;
        Ok(self.notes.remove(index))
    }

    /// The note `id`.
    ///
    /// # Errors
    ///
    /// [`NotesError::Invalid`] when no note has that id.
    pub(crate) fn note(&self, id: &str) -> Result<&Note, NotesError> {
        Ok(&self.notes[self.index(id)?])
    }

    /// The notes holding the text `query`, the newest first; all of them when
    /// it is blank.
    pub(crate) fn search(&self, query: &str) -> Vec<&Note> {
        let query = folded(query.trim());
        self.notes
            .iter()
            .rev()
            .filter(|note| note.holds(&query))
            .collect()
    }

    /// How many notes are kept.
    pub(crate) fn len(&self) -> usize {
        self.notes.len()
    }

    /// Whether no note is kept.
    pub(crate) fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    fn index(&self, id: &str) -> Result<usize, NotesError> {
        self.notes
            .iter()
            .position(|note| note.id() == id)
            // `{id:?}` keeps what the model wrote on one line.
            .ok_or_else(|| NotesError::Invalid(format!("no note has the id {id:?}")))
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{Book, MAX_NOTES, Note};

    fn ids(notes: &[&Note]) -> Vec<String> {
        notes.iter().map(|note| note.id()).collect()
    }

    #[test]
    fn a_removed_id_is_not_given_again_and_the_newest_note_comes_first() {
        let day = date(2026, 12, 24);
        let mut book = Book::default();
        book.add("un".to_owned(), day).unwrap();
        book.add("deux".to_owned(), day).unwrap();
        assert_eq!(book.remove("n2").unwrap().text, "deux");
        assert_eq!(book.add("trois".to_owned(), day).unwrap().id(), "n3");
        assert_eq!(ids(&book.search(" ")), ["n3", "n1"]);
        assert_eq!(ids(&book.search(" TROIS ")), ["n3"]);
        assert!(book.note("n2").is_err());
        assert!(book.note("1").is_err());
    }

    #[test]
    fn a_note_is_replaced_in_its_place_and_keeps_its_day() {
        let mut book = Book::default();
        book.add("un".to_owned(), date(2026, 1, 2)).unwrap();
        book.add("deux".to_owned(), date(2026, 1, 3)).unwrap();
        let changed = book.replace("n1", " autre ".to_owned()).unwrap();
        assert_eq!(
            (changed.text.as_str(), changed.date),
            ("autre", date(2026, 1, 2))
        );
        assert!(book.replace("n1", " ".to_owned()).is_err());
        assert!(book.replace("n9", "x".to_owned()).is_err());
        assert_eq!(book.note("n1").unwrap().text, "autre");
    }

    #[test]
    fn the_notes_are_bounded() {
        let day = date(2026, 12, 24);
        let mut book = Book::default();
        for n in 0..MAX_NOTES {
            book.add(n.to_string(), day).unwrap();
        }
        assert!(book.add("encore".to_owned(), day).is_err());
    }

    #[test]
    fn an_unknown_id_is_only_said_to_be_unknown() {
        let error = Book::default().index("n9").unwrap_err();
        assert_eq!(error.to_string(), "no note has the id \"n9\"");
    }
}
