//! Matching an open document's full path with the one the model gave, the
//! way Windows compares paths (case, separators and the `\\?\` prefix).

use crate::document::Selector;
use crate::error::OfficeError;

/// Whether the document an application shows is the one `selector` names.
///
/// `name` is the name the application shows, `full` the document's full
/// path; an empty `full` means a document that was never saved.
///
/// # Errors
///
/// [`OfficeError::Path`] when the model gave a path that cannot be resolved.
pub(crate) fn matches(selector: &Selector, name: &str, full: &str) -> Result<bool, OfficeError> {
    match selector {
        Selector::Name(wanted) => Ok(name.to_lowercase() == wanted.to_lowercase()),
        Selector::Path(wanted) => {
            if full.is_empty() {
                return Ok(false);
            }
            // A document never saved is named `Document1` or `Presentation1`,
            // a path that does not exist: it is not the one asked for, and
            // not an error that would hide the documents after it.
            let Ok(opened) = canonical(full) else {
                return Ok(false);
            };
            Ok(same_path(&canonical(wanted)?, &opened))
        }
    }
}

/// The canonical form of a path the model gave, or of a document's own path.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved.
pub(crate) fn canonical(path: &str) -> Result<String, OfficeError> {
    std::fs::canonicalize(path)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|source| OfficeError::Path {
            path: path.to_owned(),
            source,
        })
}

/// Two paths for the same file.
fn same_path(left: &str, right: &str) -> bool {
    normalize(left) == normalize(right)
}

/// A path as Windows compares it.
fn normalize(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths_compare_without_case_or_separators() {
        assert!(same_path(r"C:\Docs\Rapport.docx", r"c:/docs/rapport.docx"));
        assert!(same_path(
            r"\\?\C:\Docs\Rapport.docx",
            r"C:\Docs\Rapport.docx"
        ));
        assert!(!same_path(r"C:\Docs\A.docx", r"C:\Docs\B.docx"));
    }
}
