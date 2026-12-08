//! The Windows named pipe: `\\.\pipe\jarvis`, or the name `JARVIS_PIPE`
//! gives (ADR-0014, JAR-11).

use std::ffi::OsString;

use anyhow::{Context, Result};
use tokio::net::windows::named_pipe::ClientOptions;

use super::endpoint::{PIPE_ENV, Transport};

/// The pipe the shell serves.
const DEFAULT_PIPE: &str = r"\\.\pipe\jarvis";

pub(super) async fn connect() -> Result<Box<dyn Transport>> {
    let name = endpoint();
    // Opening a pipe is a system call that blocks: it runs off the async
    // threads, as every blocking I/O does (AGENTS.md).
    let client = tokio::task::spawn_blocking(move || {
        ClientOptions::new().open(&name).with_context(|| {
            format!(
                "Jarvis is not running: cannot open the pipe {}",
                name.to_string_lossy()
            )
        })
    })
    .await
    .context("the pipe cannot be opened: its task failed")??;
    Ok(Box::new(client))
}

/// The endpoint's name: [`PIPE_ENV`] when set and not empty, else
/// [`DEFAULT_PIPE`].
fn endpoint() -> OsString {
    std::env::var_os(PIPE_ENV)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| OsString::from(DEFAULT_PIPE))
}
