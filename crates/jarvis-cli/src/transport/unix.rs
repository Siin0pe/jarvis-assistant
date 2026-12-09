//! The Unix domain socket of Linux and macOS: `<data folder>/jarvis.sock`,
//! or the path `JARVIS_PIPE` gives (ADR-0014, JAR-11).

use std::path::PathBuf;

use anyhow::{Context, Result};
use tokio::net::UnixStream;

use super::endpoint::{PIPE_ENV, Transport};

/// The socket inside the data folder.
const SOCKET_FILE: &str = "jarvis.sock";

/// Environment variable that moves the data folder, as `jarvis-storage`
/// reads it.
const DATA_DIR_ENV: &str = "JARVIS_DATA_DIR";

/// The folder `jarvis-storage` puts under the system's local data folder.
const APP_FOLDER: &str = "Jarvis";

pub(super) async fn connect() -> Result<Box<dyn Transport>> {
    let path = endpoint()?;
    let stream = UnixStream::connect(&path).await.with_context(|| {
        format!(
            "Jarvis is not running: cannot connect to {}",
            path.display()
        )
    })?;
    Ok(Box::new(stream))
}

/// The endpoint's path: [`PIPE_ENV`] when set and not empty, else the
/// socket of the data folder.
fn endpoint() -> Result<PathBuf> {
    if let Some(pipe) = std::env::var_os(PIPE_ENV).filter(|path| !path.is_empty()) {
        return Ok(PathBuf::from(pipe));
    }
    let data = match std::env::var_os(DATA_DIR_ENV).filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        // No shared folder as a fallback: another user could listen there.
        None => dirs::data_local_dir()
            .context("no local data folder: set JARVIS_PIPE")?
            .join(APP_FOLDER),
    };
    Ok(data.join(SOCKET_FILE))
}
