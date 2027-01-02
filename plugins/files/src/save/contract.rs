//! What saving a file needs from a system (ADR-0234): each system's
//! `SystemNewFile` implements it.

use std::path::Path;

use tempfile::NamedTempFile;

/// The temporary file that becomes a new file once renamed.
pub(super) trait NewFile {
    /// A temporary file in `folder`, with the rights a new file gets here.
    fn temporary(folder: &Path) -> std::io::Result<NamedTempFile>;
}
