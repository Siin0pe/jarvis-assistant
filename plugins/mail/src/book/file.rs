//! `mail.json` on disk: its version and the crash-safe write. Blocking: the
//! server calls these on a blocking thread.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::{Book, Rule, Sort};
use crate::error::MailError;
use crate::template::Template;

/// Name of the file in the plugin's folder.
pub(crate) const FILE_NAME: &str = "mail.json";

/// The version this build writes and reads.
const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct File {
    version: u32,
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(default)]
    sorts: Vec<Sort>,
    #[serde(default)]
    templates: Vec<Template>,
}

impl Book {
    /// The record of `folder`; no file means an empty one.
    ///
    /// # Errors
    ///
    /// [`MailError::Io`] when the file cannot be read, [`MailError::Unreadable`]
    /// when it is not one this build can use.
    pub(crate) fn load(folder: &Path) -> Result<Self, MailError> {
        let path = folder.join(FILE_NAME);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Book::default()),
            Err(source) => return Err(MailError::Io { path, source }),
        };
        let file: File = serde_json::from_slice(&bytes).map_err(|error| MailError::Unreadable {
            path: path.clone(),
            reason: format!(
                "{:?} at line {}, column {}",
                error.classify(),
                error.line(),
                error.column()
            ),
        })?;
        if file.version != VERSION {
            return Err(MailError::Unreadable {
                path,
                reason: format!(
                    "version {}, and this build reads version {VERSION}",
                    file.version
                ),
            });
        }
        Ok(Self {
            rules: file.rules,
            sorts: file.sorts,
            templates: file.templates,
        })
    }

    /// Writes `book`, crash safe: a temporary file in the same folder, synced,
    /// then renamed into place, as `jarvis.reminders` writes its file.
    ///
    /// # Errors
    ///
    /// [`MailError::Io`] when the folder or the file cannot be written.
    pub(crate) fn save(&self, folder: &Path) -> Result<(), MailError> {
        let book = self;
        let path = folder.join(FILE_NAME);
        fs::create_dir_all(folder).map_err(io_at(folder))?;
        let file = File {
            version: VERSION,
            rules: book.rules.clone(),
            sorts: book.sorts.clone(),
            templates: book.templates.clone(),
        };
        let mut temporary = NamedTempFile::new_in(folder).map_err(io_at(folder))?;
        serde_json::to_writer_pretty(&mut temporary, &file).map_err(|error| MailError::Io {
            path: path.clone(),
            source: io::Error::other(error),
        })?;
        temporary.write_all(b"\n").map_err(io_at(&path))?;
        temporary.as_file().sync_all().map_err(io_at(&path))?;
        // `keep` then `std::fs::rename`, for the reasons `jarvis.reminders`'
        // store gives: `persist` is refused on Windows while the file is read,
        // and `keep` clears the temporary attribute first.
        let kept = temporary
            .into_temp_path()
            .keep()
            .map_err(|error| MailError::Io {
                path: path.clone(),
                source: error.error,
            })?;
        if let Err(source) = fs::rename(&kept, &path) {
            if let Err(cleanup) = fs::remove_file(&kept) {
                drop(cleanup);
            }
            return Err(MailError::Io { path, source });
        }
        Ok(())
    }
}

fn io_at(path: &Path) -> impl Fn(io::Error) -> MailError + '_ {
    move |source| MailError::Io {
        path: PathBuf::from(path),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_round_trips_and_a_foreign_version_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(Book::load(folder.path()).unwrap(), Book::default());
        let mut book = Book::default();
        book.add_rule("r1".into(), "Les newsletters vont dans Lectures")
            .unwrap();
        book.add_template(
            Template::new("t1".into(), "Relance", "Devis {numéro}", "Bonjour {prénom}").unwrap(),
        )
        .unwrap();
        book.save(folder.path()).unwrap();
        assert_eq!(Book::load(folder.path()).unwrap(), book);
        fs::write(
            folder.path().join(FILE_NAME),
            r#"{"version": 9, "rules": []}"#,
        )
        .unwrap();
        assert!(matches!(
            Book::load(folder.path()),
            Err(MailError::Unreadable { .. })
        ));
    }
}
