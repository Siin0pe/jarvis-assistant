//! The blocking file I/O an install runs off its async threads.

use std::io;
use std::path::Path;

use crate::error::{ModelsError, Result};

/// Runs blocking file I/O about `path` on a blocking thread.
pub(super) async fn blocking<T: Send + 'static>(
    path: &Path,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| ModelsError::Io {
            path: path.to_owned(),
            source: io::Error::other(err),
        })?
}
