//! Which file the Excel tools open.

use std::path::PathBuf;

use crate::error::OfficeError;

/// The file at `path`, canonical, when it is an Excel workbook by its name.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved, and
/// [`OfficeError::Invalid`] when it is not a `.xlsx` or `.xlsm` file.
pub(super) fn workbook_path(path: &str) -> Result<PathBuf, OfficeError> {
    let canonical = std::fs::canonicalize(path).map_err(|source| OfficeError::Path {
        path: path.to_owned(),
        source,
    })?;
    let known = canonical
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("xlsx") || extension.eq_ignore_ascii_case("xlsm")
        });
    if !known || !canonical.is_file() {
        return Err(OfficeError::Invalid(format!(
            "{path:?} is not a .xlsx or .xlsm file"
        )));
    }
    Ok(canonical)
}
