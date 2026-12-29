//! A rendered document written to its file: a temporary file in the same
//! folder, synced, then renamed over the target, so a failure never leaves a
//! half-written document. A file that must replace nothing is staged in a
//! temporary folder beside its target first, then moved, or copied where the
//! file system cannot move without replacing.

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

/// Renders `document` in `format` and writes it at `path`, where nothing may
/// stand yet: the file is staged in a temporary folder of the same folder,
/// then moved there without replacing, so a file that appears meanwhile is
/// kept too. Where the move is refused, the staged file is copied into a new
/// file instead.
///
/// # Errors
///
/// [`StudyError::CorrectionExists`] when `path` is taken,
/// [`StudyError::Save`] when the file cannot be written, and the other errors
/// of [`write`].
pub(crate) fn write_new(path: &str, format: Format, document: &Document) -> Result<(), StudyError> {
    format.check_path(path)?;
    let target = resolved_path(path)?;
    let save = |source| StudyError::Save {
        path: path.to_owned(),
        source,
    };
    let (Some(folder), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(StudyError::Invalid(format!("{path:?} is not a file path")));
    };
    let staging = tempfile::Builder::new()
        .prefix(".jarvis-study-")
        .tempdir_in(folder)
        .map_err(save)?;
    let staged = staging.path().join(name);
    let staged_text = staged
        .to_str()
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} is not in a UTF-8 folder")))?;
    // The staging folder is gone once this returns: the error names `path`.
    write(staged_text, format, document).map_err(|error| unstaged(error, path))?;
    let staged = tempfile::TempPath::try_from_path(staged).map_err(save)?;
    let Err(refused) = staged.persist_noclobber(&target) else {
        return Ok(());
    };
    copy_unmoved(refused.error, &refused.path, &target).map_err(|source| {
        if source.kind() == std::io::ErrorKind::AlreadyExists {
            StudyError::CorrectionExists {
                path: path.to_owned(),
            }
        } else {
            save(source)
        }
    })
}

/// The error of a staged write, told of `path`, the file that was not written.
fn unstaged(error: StudyError, path: &str) -> StudyError {
    let source = match error {
        StudyError::Io { source, .. } => source,
        StudyError::Source { reason, .. } => std::io::Error::other(reason),
        other => return other,
    };
    StudyError::Save {
        path: path.to_owned(),
        source,
    }
}

/// What follows a refused move of `staged` to `target`: unless the target is
/// taken, `staged` is copied into a new file, for a file system that can
/// neither rename without replacing nor hard link (some network and FUSE
/// mounts).
fn copy_unmoved(refusal: std::io::Error, staged: &Path, target: &Path) -> std::io::Result<()> {
    if refusal.kind() == std::io::ErrorKind::AlreadyExists {
        return Err(refusal);
    }
    copy_into_new(&mut std::fs::File::open(staged)?, target)
}

/// Copies `from` into a new file at `target`. A copy that fails removes that
/// file, or says that it stayed.
fn copy_into_new(from: &mut impl std::io::Read, target: &Path) -> std::io::Result<()> {
    let mut to = std::fs::File::create_new(target)?;
    let Err(error) = std::io::copy(from, &mut to).and_then(|_| to.sync_all()) else {
        return Ok(());
    };
    drop(to);
    Err(match std::fs::remove_file(target) {
        Err(removal) if removal.kind() != std::io::ErrorKind::NotFound => {
            std::io::Error::other(format!(
                "{error}; an incomplete file stayed at '{}', which could not be removed: {removal}",
                target.display()
            ))
        }
        Ok(()) | Err(_) => error,
    })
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

/// `path`, absolute, with its folder canonical.
fn resolved_path(path: &str) -> Result<PathBuf, StudyError> {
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
    Ok(folder.join(name))
}

/// The path of a file to write that may not exist yet: resolved, and not a
/// symbolic link, a folder or a read-only file.
fn new_file_path(path: &str) -> Result<PathBuf, StudyError> {
    let target = resolved_path(path)?;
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
    use super::{
        Document, Format, StudyError, copy_into_new, copy_unmoved, unstaged, write, write_new,
    };
    use jarvis_protocol::Lang;

    use crate::document::Part;

    fn document() -> Document {
        Document {
            kind: "Fiche de révision".to_owned(),
            title: "Les pointeurs".to_owned(),
            course: None,
            language: Lang::Fr,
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
    fn a_new_document_replaces_nothing_and_leaves_no_temporary_one() {
        for (name, format) in [("fiche.md", Format::Md), ("fiche.docx", Format::Docx)] {
            let dir = tempfile::tempdir().expect("a folder");
            let path = dir.path().join(name);
            let path_text = path.to_str().expect("the path is UTF-8");
            write_new(path_text, format, &document()).expect("the document is written");
            let written = std::fs::read(&path).expect("the file reads");
            let error = write_new(path_text, format, &document()).expect_err("the path is taken");
            assert!(
                matches!(error, StudyError::CorrectionExists { .. }),
                "{error:?}"
            );
            assert_eq!(std::fs::read(&path).expect("the file reads"), written);
            let names: Vec<_> = std::fs::read_dir(dir.path())
                .expect("the folder reads")
                .map(|entry| entry.expect("an entry").file_name())
                .collect();
            assert_eq!(names, [std::ffi::OsString::from(name)]);
        }
    }

    #[test]
    fn a_refused_move_copies_into_a_new_file_only() {
        use std::io::{Error, ErrorKind};
        let dir = tempfile::tempdir().expect("a folder");
        let staged = dir.path().join("staged");
        std::fs::write(&staged, "nouveau").expect("the staged file");
        let target = dir.path().join("fiche.md");
        let refusal = |kind| Error::from(kind);

        let error = copy_unmoved(refusal(ErrorKind::AlreadyExists), &staged, &target)
            .expect_err("the target was taken");
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert!(!target.exists());

        copy_unmoved(refusal(ErrorKind::Unsupported), &staged, &target).expect("copied");
        assert_eq!(std::fs::read(&target).expect("the file reads"), b"nouveau");

        std::fs::write(&target, "ancien").expect("an existing file");
        let error = copy_unmoved(refusal(ErrorKind::Unsupported), &staged, &target)
            .expect_err("the target is taken");
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&target).expect("the file reads"), b"ancien");
    }

    #[test]
    fn a_failed_staged_write_names_the_file_that_was_not_written() {
        let staged = || "staged/fiche.docx".to_owned();
        for error in [
            StudyError::Io {
                path: staged(),
                source: std::io::Error::other("full"),
            },
            StudyError::Source {
                path: staged(),
                reason: "full".to_owned(),
            },
        ] {
            let told = unstaged(error, "fiche.docx").to_string();
            assert_eq!(told, "\"fiche.docx\" could not be written: full");
        }
    }

    #[test]
    fn a_failed_copy_leaves_no_file() {
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("broken"))
            }
        }
        let dir = tempfile::tempdir().expect("a folder");
        let target = dir.path().join("fiche.md");
        let error = copy_into_new(&mut Broken, &target).expect_err("the copy fails");
        assert_eq!(error.to_string(), "broken");
        assert!(!target.exists());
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

    #[test]
    fn a_relative_path_is_refused_in_pdf_and_word() {
        for (path, format) in [("fiche.pdf", Format::Pdf), ("fiche.docx", Format::Docx)] {
            for result in [
                write(path, format, &document()),
                write_new(path, format, &document()),
            ] {
                let error = result.expect_err("a relative path is refused");
                assert!(
                    matches!(&error, StudyError::Invalid(message) if message.contains("not an absolute path")),
                    "{path}: {error:?}"
                );
            }
        }
    }
}
