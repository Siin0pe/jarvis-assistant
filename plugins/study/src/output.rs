//! A rendered document written to its file: a temporary file in the same
//! folder, synced, then renamed over the target, so a failure never leaves a
//! half-written document.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::document::{Document, Format};
use crate::error::StudyError;
use crate::render;

/// Renders `document` in `format` and writes it at `path`, replacing the
/// file there.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the path does not end with the format's
/// extension, is not absolute, is a folder, a symbolic link or a read-only
/// file; [`StudyError::Path`] when its folder cannot be resolved;
/// [`StudyError::Io`] when the file cannot be written; and the errors of
/// [`jarvis_ooxml::docx::write`] for a Word document.
pub(crate) fn write(path: &str, format: Format, document: &Document) -> Result<(), StudyError> {
    format.check_path(path)?;
    match format {
        Format::Docx => jarvis_ooxml::docx::write(path, &render::docx::blocks(document))?,
        Format::Pdf => write_bytes(path, &render::pdf::render(document)?)?,
        Format::Html => write_bytes(path, render::html::render(document).as_bytes())?,
        Format::Md => write_bytes(path, render::markdown::render(document).as_bytes())?,
    }
    Ok(())
}

/// Writes `bytes` at `path` through a temporary file in the same folder.
fn write_bytes(path: &str, bytes: &[u8]) -> Result<(), StudyError> {
    let target = new_file_path(path)?;
    let io = |source| StudyError::Io {
        path: path.to_owned(),
        source,
    };
    let folder = target
        .parent()
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no folder")))?;
    let mut temporary = tempfile::Builder::new()
        .prefix(".jarvis-study-")
        .tempfile_in(folder)
        .map_err(io)?;
    temporary.write_all(bytes).map_err(io)?;
    temporary.as_file().sync_all().map_err(io)?;
    temporary
        .persist(&target)
        .map_err(|error| io(error.error))?;
    Ok(())
}

/// The path of a file to write that may not exist yet: absolute, its folder
/// canonical, and not a symbolic link, a folder or a read-only file.
fn new_file_path(path: &str) -> Result<PathBuf, StudyError> {
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(StudyError::Invalid(format!(
            "{path:?} is not an absolute path"
        )));
    }
    let name = candidate
        .file_name()
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} is not a file path")))?;
    let folder = candidate
        .parent()
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no folder")))?;
    let folder = std::fs::canonicalize(folder).map_err(|source| StudyError::Path {
        path: path.to_owned(),
        source,
    })?;
    let target = folder.join(name);
    match std::fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(StudyError::Invalid(format!("{path:?} is a symbolic link")))
        }
        Ok(metadata) if metadata.is_dir() => {
            Err(StudyError::Invalid(format!("{path:?} is a folder")))
        }
        Ok(metadata) if metadata.permissions().readonly() => {
            Err(StudyError::Invalid(format!("{path:?} is a read-only file")))
        }
        Ok(_) => Ok(target),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(target),
        Err(source) => Err(StudyError::Io {
            path: path.to_owned(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{Document, Format, StudyError, write};
    use crate::document::{Language, Part};

    fn document() -> Document {
        Document {
            kind: "Fiche de révision".to_owned(),
            title: "Les pointeurs".to_owned(),
            course: None,
            language: Language::Fr,
            parts: vec![Part::Text("Un pointeur garde une adresse.".to_owned())],
        }
    }

    #[test]
    fn a_document_replaces_the_file_and_leaves_no_temporary_one() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("fiche.md");
        std::fs::write(&path, "ancien").expect("the old file is written");
        let path_text = path.to_str().expect("the path is UTF-8");
        write(path_text, Format::Md, &document()).expect("the document is written");
        let written = std::fs::read_to_string(&path).expect("the file reads");
        assert!(written.starts_with("# Les pointeurs"), "{written}");
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .expect("the folder reads")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from("fiche.md")]);
    }

    #[test]
    fn a_folder_or_a_relative_path_is_refused() {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::create_dir(dir.path().join("fiche.html")).expect("a folder");
        let folder = dir.path().join("fiche.html");
        for path in [folder.to_str().expect("the path is UTF-8"), "fiche.html"] {
            let error = write(path, Format::Html, &document()).expect_err("the path is refused");
            assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        }
    }
}
