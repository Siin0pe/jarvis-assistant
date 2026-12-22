//! Which file a tool opens, by its name.

use std::path::PathBuf;

use crate::error::OfficeError;

/// The file at `path`, canonical, when its name ends as one of `extensions`.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved, and
/// [`OfficeError::Invalid`] when it is no such file.
pub(super) fn office_file(path: &str, extensions: &[&str]) -> Result<PathBuf, OfficeError> {
    let canonical = std::fs::canonicalize(path).map_err(|source| OfficeError::Path {
        path: path.to_owned(),
        source,
    })?;
    let known = canonical
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        });
    if !known || !canonical.is_file() {
        return Err(OfficeError::Invalid(format!(
            "{path:?} is not a .{} file",
            extensions.join(" or .")
        )));
    }
    Ok(canonical)
}
