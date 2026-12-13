//! The local agenda: one `.ics` file per event the plugin creates or per
//! calendar the user imports, in `calendar/` of the plugin's data folder.
//! A file is written once, on a temporary file synced then renamed, and
//! never changed or deleted by the plugin.
//!
//! Blocking file I/O: the server calls it on the blocking pool.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

use crate::error::AgendaError;

/// The folder of the local agenda's files, under the plugin's own.
const FOLDER: &str = "calendar";

/// The largest calendar file read, 10 MiB: a calendar of years exported
/// from Outlook or Google weighs a few megabytes; proposed.
pub(crate) const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// The most files the local agenda reads.
const MAX_FILES: usize = 1_000;

/// One file of the local agenda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalFile {
    /// Its name, as an error names it.
    pub(crate) name: String,
    /// Its text.
    pub(crate) text: String,
}

/// The local agenda of the plugin's folder `data`.
#[derive(Debug, Clone)]
pub(crate) struct LocalAgenda {
    folder: PathBuf,
}

impl LocalAgenda {
    /// The local agenda under `data`.
    pub(crate) fn new(data: &Path) -> Self {
        Self {
            folder: data.join(FOLDER),
        }
    }

    /// Every `.ics` file of the agenda, by name; none when the folder does
    /// not exist yet.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Io`] when a file cannot be read,
    /// [`AgendaError::TooLarge`] for one past [`MAX_FILE_BYTES`], and
    /// [`AgendaError::Unreadable`] for one that is not UTF-8.
    pub(crate) fn files(&self) -> Result<Vec<LocalFile>, AgendaError> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(io_error(&self.folder, source)),
        };
        let mut paths = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| io_error(&self.folder, source))?;
            let path = entry.path();
            let is_calendar = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"));
            let kind = entry
                .file_type()
                .map_err(|source| io_error(&path, source))?;
            if is_calendar && kind.is_file() {
                paths.push(path);
            }
        }
        paths.sort();
        paths.truncate(MAX_FILES);
        paths.iter().map(|path| read_calendar(path)).collect()
    }

    /// Writes `text` as the new file `name` (`<uid>.ics`): refused, never
    /// replaced, when a file of that name exists.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Io`] when the folder or the file cannot be written.
    pub(crate) fn add(&self, name: &str, text: &str) -> Result<PathBuf, AgendaError> {
        fs::create_dir_all(&self.folder).map_err(|source| io_error(&self.folder, source))?;
        let path = self.folder.join(name);
        let mut temporary =
            NamedTempFile::new_in(&self.folder).map_err(|source| io_error(&self.folder, source))?;
        temporary
            .write_all(text.as_bytes())
            .map_err(|source| io_error(&path, source))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|source| io_error(&path, source))?;
        // `persist_noclobber` refuses a file that exists: two events never
        // share a file, and the plugin never overwrites one.
        temporary
            .persist_noclobber(&path)
            .map_err(|error| io_error(&path, error.error))?;
        Ok(path)
    }
}

/// The text of the calendar file `path`, at most [`MAX_FILE_BYTES`].
///
/// # Errors
///
/// [`AgendaError::Io`], [`AgendaError::TooLarge`] or
/// [`AgendaError::Unreadable`] for text that is not UTF-8.
pub(crate) fn read_calendar(path: &Path) -> Result<LocalFile, AgendaError> {
    let file = fs::File::open(path).map_err(|source| io_error(path, source))?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| io_error(path, source))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_FILE_BYTES {
        return Err(AgendaError::TooLarge {
            path: path.to_owned(),
            max: MAX_FILE_BYTES,
        });
    }
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let text = String::from_utf8(bytes).map_err(|_not_utf8| AgendaError::Unreadable {
        source_name: name.clone(),
        reason: "it is not UTF-8 text".to_owned(),
    })?;
    Ok(LocalFile { name, text })
}

fn io_error(path: &Path, source: io::Error) -> AgendaError {
    AgendaError::Io {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_written_once_and_never_replaced() {
        let data = tempfile::tempdir().unwrap();
        let agenda = LocalAgenda::new(data.path());
        assert_eq!(agenda.files().unwrap(), Vec::new());

        agenda.add("a.ics", "first").unwrap();
        assert!(agenda.add("a.ics", "second").is_err());

        let files = agenda.files().unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].text, "first");
    }

    #[test]
    fn only_ics_files_are_read() {
        let data = tempfile::tempdir().unwrap();
        let agenda = LocalAgenda::new(data.path());
        agenda.add("a.ics", "x").unwrap();
        agenda.add("notes.txt", "y").unwrap();
        assert_eq!(agenda.files().unwrap().len(), 1);
    }

    #[test]
    fn a_file_past_the_limit_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("big.ics");
        let size = usize::try_from(MAX_FILE_BYTES).unwrap() + 1;
        fs::write(&path, vec![b'a'; size]).unwrap();
        assert!(matches!(
            read_calendar(&path),
            Err(AgendaError::TooLarge { .. })
        ));
    }
}
