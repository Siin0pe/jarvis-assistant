//! The path a course file is read from, and the kind its extension names.

use std::path::{Path, PathBuf};

use crate::course::model::Kind;
use crate::error::StudyError;

/// The course's canonical path and kind.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the path is not absolute or not a file,
/// [`StudyError::Path`] when it cannot be resolved, [`StudyError::Io`] when
/// its metadata cannot be read, and [`StudyError::Unsupported`] when its
/// extension is not `.pdf`, `.docx` or `.pptx`.
pub(crate) fn course_path(path: &str) -> Result<(PathBuf, Kind), StudyError> {
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(StudyError::Invalid(format!(
            "{path:?} is not an absolute path"
        )));
    }
    let canonical = std::fs::canonicalize(candidate).map_err(|source| StudyError::Path {
        path: path.to_owned(),
        source,
    })?;
    let metadata = std::fs::metadata(&canonical).map_err(|source| StudyError::Io {
        path: display(&canonical),
        source,
    })?;
    if !metadata.is_file() {
        return Err(StudyError::Invalid(format!("{path:?} is not a file")));
    }
    let kind = match canonical
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("pdf") => Kind::Pdf,
        Some("docx") => Kind::Word,
        Some("pptx") => Kind::PowerPoint,
        _ => {
            return Err(StudyError::Unsupported {
                path: path.to_owned(),
            });
        }
    };
    Ok((canonical, kind))
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
