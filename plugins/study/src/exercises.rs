//! The exercises and their separate correction, written as two Word
//! documents from the blocks the model composed.

use std::path::Path;

use jarvis_ooxml::docx;
use tokio_util::sync::CancellationToken;

use crate::error::StudyError;
use crate::sheet;

/// The most each of the two documents may hold: 32 KiB of UTF-8, proposed
/// (JAR-34), the revision sheet's limit (JAR-33). The core bounds the model's
/// whole answer by the profile's context.
pub const MAX_EXERCISES_BYTES: usize = 32 * 1024;

/// The suffix the correction's file name takes: `exercices.docx` becomes
/// `exercices-corrige.docx`, in the same folder.
pub const CORRECTION_SUFFIX: &str = "-corrige";

/// Writes the exercises at `path` and their correction beside it, named
/// `<stem>-corrige.docx`.
///
/// The exercise document takes `title`; the correction's title is
/// `Corrigé — {title}`. Both contents use the sheet's line syntax: `# Heading`,
/// `## Subheading`, `- Bullet` or a paragraph.
///
/// Both contents are checked before either file is written. The pair is not
/// atomic: a failure on the correction leaves the exercises file written, and
/// [`StudyError::Partial`] says so. A cancel before the first write writes
/// nothing; once the first file is written the call finishes both.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the title or a content is empty or past its
/// limit, [`StudyError::Path`] when the folder cannot be resolved,
/// [`StudyError::Cancelled`] when the call is cancelled before the first file
/// is written, [`StudyError::Partial`] when the exercises are written but the
/// correction is not, and the errors of [`jarvis_ooxml::docx::write`] when the
/// exercises cannot be written.
pub(crate) fn write(
    path: &str,
    title: &str,
    exercises: &str,
    correction: &str,
    cancel: &CancellationToken,
) -> Result<String, StudyError> {
    let title = title.trim();
    sheet::check_title(title, "exercises")?;
    sheet::check_content(exercises, "exercises", MAX_EXERCISES_BYTES)?;
    sheet::check_content(correction, "correction", MAX_EXERCISES_BYTES)?;
    let correction_path = correction_path(path)?;
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    docx::write(path, &sheet::blocks(title, exercises))?;
    let correction_title = format!("Corrigé — {title}");
    match docx::write(
        &correction_path,
        &sheet::blocks(&correction_title, correction),
    ) {
        Ok(()) => Ok(correction_path),
        Err(error) => Err(StudyError::Partial {
            exercises: path.to_owned(),
            source: Box::new(error.into()),
        }),
    }
}

/// The correction's path: the exercises file's folder and stem, then
/// [`CORRECTION_SUFFIX`], then `.docx`.
fn correction_path(path: &str) -> Result<String, StudyError> {
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(StudyError::Invalid(format!(
            "{path:?} is not an absolute path"
        )));
    }
    let extension = candidate.extension().and_then(std::ffi::OsStr::to_str);
    if !extension.is_some_and(|extension| extension.eq_ignore_ascii_case("docx")) {
        return Err(StudyError::Invalid(format!("{path:?} is not a .docx file")));
    }
    let stem = candidate
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no file name")))?;
    let folder = candidate
        .parent()
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no folder")))?;
    let correction = folder.join(format!("{stem}{CORRECTION_SUFFIX}.docx"));
    correction
        .into_os_string()
        .into_string()
        .map_err(|not_utf8| {
            StudyError::Invalid(format!("{} is not a UTF-8 path", not_utf8.display()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path_in(dir: &std::path::Path, name: &str) -> String {
        dir.join(name).to_string_lossy().into_owned()
    }

    #[test]
    fn the_correction_is_written_beside_the_exercises() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.docx");
        let correction = write(
            &path,
            "Chapitre 3",
            "# Questions\n- Que vaut 2 + 2 ?\n\nSources : page 1.",
            "# Réponses\n- 4\n\nSources : page 1.",
            &CancellationToken::new(),
        )
        .expect("the pair is written");
        assert_eq!(correction, path_in(dir.path(), "exercices-corrige.docx"));
        assert_eq!(
            docx::read(&path).expect("the exercises read"),
            "Chapitre 3\nQuestions\n• Que vaut 2 + 2 ?\nSources : page 1."
        );
        assert_eq!(
            docx::read(&correction).expect("the correction reads"),
            "Corrigé — Chapitre 3\nRéponses\n• 4\nSources : page 1."
        );
    }

    #[test]
    fn an_empty_correction_writes_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.docx");
        let error = write(
            &path,
            "Chapitre 3",
            "- Une question",
            "  \n",
            &CancellationToken::new(),
        )
        .expect_err("an empty correction is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        assert!(!std::path::Path::new(&path).exists());
        assert!(!dir.path().join("exercices-corrige.docx").exists());
    }

    #[test]
    fn a_cancelled_call_writes_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.docx");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error = write(
            &path,
            "Chapitre 3",
            "- Une question",
            "- Une réponse",
            &cancel,
        )
        .expect_err("the write is cancelled");
        assert!(matches!(error, StudyError::Cancelled), "{error:?}");
        assert!(!std::path::Path::new(&path).exists());
    }

    #[test]
    fn a_failed_correction_says_the_exercises_were_written() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.docx");
        // A folder where the correction's file must go: the second write
        // fails after the first one succeeded.
        std::fs::create_dir(dir.path().join("exercices-corrige.docx")).expect("a folder");
        let error = write(
            &path,
            "Chapitre 3",
            "- Une question",
            "- Une réponse",
            &CancellationToken::new(),
        )
        .expect_err("the correction cannot be written");
        assert!(matches!(error, StudyError::Partial { .. }), "{error:?}");
        assert!(std::path::Path::new(&path).exists());
    }

    #[test]
    fn the_correction_keeps_the_stem_and_the_folder() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "Cours.DOCX");
        assert_eq!(
            correction_path(&path).expect("a correction path"),
            path_in(dir.path(), "Cours-corrige.docx")
        );
        let path = path_in(dir.path(), "a.b.docx");
        assert_eq!(
            correction_path(&path).expect("a correction path"),
            path_in(dir.path(), "a.b-corrige.docx")
        );
    }

    #[test]
    fn a_path_that_is_not_an_absolute_docx_is_refused() {
        for path in ["exercices.docx", "/tmp/exercices.txt"] {
            let error = correction_path(path).expect_err("the path is refused");
            assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        }
    }
}
