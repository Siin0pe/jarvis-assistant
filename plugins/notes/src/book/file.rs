//! `notes.json` on disk: its version and the crash-safe write. Blocking: the
//! server calls these on a blocking thread.

use std::borrow::Cow;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::Book;
use crate::error::NotesError;
use crate::note::{MAX_NOTES, Note};

/// Name of the file in the plugin's folder.
pub(crate) const FILE_NAME: &str = "notes.json";

/// The version this build writes and reads.
const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct File<'a> {
    version: u32,
    next: u64,
    notes: Vec<Stored<'a>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored<'a> {
    id: u64,
    text: Cow<'a, str>,
    date: Cow<'a, str>,
}

impl Book {
    /// The record of `folder`; no file means an empty one.
    ///
    /// # Errors
    ///
    /// [`NotesError::Io`] when the file cannot be read,
    /// [`NotesError::Unreadable`] when it is not one this build can use, a
    /// note out of its bounds included.
    pub(crate) fn load(folder: &Path) -> Result<Self, NotesError> {
        let path = folder.join(FILE_NAME);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Book::default()),
            Err(source) => return Err(NotesError::Io { path, source }),
        };
        parse(&bytes).map_err(|reason| NotesError::Unreadable { path, reason })
    }

    /// Writes the record, crash safe: a temporary file in the same folder,
    /// synced, then renamed into place, as `jarvis.reminders` writes its file.
    ///
    /// # Errors
    ///
    /// [`NotesError::Io`] when the folder or the file cannot be written.
    pub(crate) fn save(&self, folder: &Path) -> Result<(), NotesError> {
        let path = folder.join(FILE_NAME);
        fs::create_dir_all(folder).map_err(io_at(folder))?;
        let file = File {
            version: VERSION,
            next: self.next,
            notes: self
                .notes
                .iter()
                .map(|note| Stored {
                    id: note.number,
                    text: Cow::Borrowed(&note.text),
                    date: Cow::Owned(note.date.to_string()),
                })
                .collect(),
        };
        let mut temporary = NamedTempFile::new_in(folder).map_err(io_at(folder))?;
        // Built whole, then written once: the file is not buffered.
        let mut bytes = serde_json::to_vec_pretty(&file).map_err(|error| NotesError::Io {
            path: path.clone(),
            source: io::Error::other(error),
        })?;
        bytes.push(b'\n');
        temporary.write_all(&bytes).map_err(io_at(&path))?;
        temporary.as_file().sync_all().map_err(io_at(&path))?;
        // `keep` then `std::fs::rename`, for the reasons `jarvis.reminders`'
        // store gives: `persist` is refused on Windows while the file is read,
        // and `keep` clears the temporary attribute first.
        let kept = temporary
            .into_temp_path()
            .keep()
            .map_err(|error| NotesError::Io {
                path: path.clone(),
                source: error.error,
            })?;
        if let Err(source) = fs::rename(&kept, &path) {
            if let Err(cleanup) = fs::remove_file(&kept) {
                drop(cleanup);
            }
            return Err(NotesError::Io { path, source });
        }
        Ok(())
    }
}

/// The record `bytes` hold, or why not, without a note's text.
fn parse(bytes: &[u8]) -> Result<Book, String> {
    let file: File<'_> = serde_json::from_slice(bytes).map_err(|error| {
        format!(
            "{:?} at line {}, column {}",
            error.classify(),
            error.line(),
            error.column()
        )
    })?;
    if file.version != VERSION {
        return Err(format!(
            "version {}, and this build reads version {VERSION}",
            file.version
        ));
    }
    if file.notes.len() > MAX_NOTES {
        return Err(format!("more than {MAX_NOTES} notes"));
    }
    // Each note goes through the same checks as one the model adds, so a file
    // edited by hand holds no note the plugin refuses.
    let mut notes: Vec<Note> = Vec::with_capacity(file.notes.len());
    for stored in file.notes {
        let number = stored.id;
        let previous = notes.last().map_or(0, |note| note.number);
        if number <= previous || number >= file.next {
            return Err(format!(
                "note n{number} is out of order, or not below the next id"
            ));
        }
        let date: Date = stored
            .date
            .parse()
            .map_err(|_not_a_date| format!("note n{number} has no readable date"))?;
        let note = Note::new(number, stored.text.into_owned(), date)
            .map_err(|error| format!("note n{number}: {error}"))?;
        notes.push(note);
    }
    if file.next == 0 {
        return Err("the next id is 0".to_owned());
    }
    Ok(Book {
        next: file.next,
        notes,
    })
}

fn io_at(path: &Path) -> impl Fn(io::Error) -> NotesError + '_ {
    move |source| NotesError::Io {
        path: PathBuf::from(path),
        source,
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{Book, FILE_NAME, NotesError, fs};

    #[test]
    fn a_book_round_trips_with_its_next_id() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Book::load(folder.path()).unwrap(), Book::default());
        let mut book = Book::default();
        book.add("un\ndeux".to_owned(), date(2026, 12, 24)).unwrap();
        book.add("trois".to_owned(), date(2026, 12, 25)).unwrap();
        // The last note removed: only `next` remembers its id.
        book.remove("n2").unwrap();
        book.save(folder.path()).unwrap();
        let mut loaded = Book::load(folder.path()).unwrap();
        assert_eq!(loaded, book);
        assert_eq!(
            loaded
                .add("quatre".to_owned(), date(2026, 12, 26))
                .unwrap()
                .id(),
            "n3"
        );
    }

    #[test]
    fn a_file_the_plugin_would_not_write_is_refused_without_its_text() {
        let note = r#"{"id": 1, "text": "secret", "date": "2026-12-24"}"#;
        let folder = tempfile::tempdir().unwrap();
        for stored in [
            "not json".to_owned(),
            r#"{"version": 9, "next": 1, "notes": []}"#.to_owned(),
            r#"{"version": 1, "notes": []}"#.to_owned(),
            r#"{"version": 1, "next": 0, "notes": []}"#.to_owned(),
            format!(r#"{{"version": 1, "next": 1, "notes": [{note}]}}"#),
            format!(r#"{{"version": 1, "next": 2, "notes": [{note}, {note}]}}"#),
            r#"{"version": 1, "next": 2, "notes": [{"id": 1, "text": " ", "date": "2026-12-24"}]}"#
                .to_owned(),
            r#"{"version": 1, "next": 2, "notes": [{"id": 1, "text": "secret", "date": "hier"}]}"#
                .to_owned(),
            r#"{"version": 1, "next": 2, "notes": [], "secret": 1}"#.to_owned(),
        ] {
            fs::write(folder.path().join(FILE_NAME), &stored).unwrap();
            let refused = Book::load(folder.path()).unwrap_err();
            assert!(
                matches!(refused, NotesError::Unreadable { .. }),
                "{stored}: {refused}"
            );
            assert!(!refused.to_string().contains("secret"), "{refused}");
        }
    }
}
