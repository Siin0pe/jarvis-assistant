//! The local pipe between the CLI and the core: a Windows named pipe, and
//! a Unix domain socket on Linux and macOS (ADR-0014 leaves the choice to
//! JAR-11).
//!
//! The endpoint is `\\.\pipe\jarvis` on Windows and
//! `<data folder>/jarvis.sock` elsewhere, the data folder being
//! `JARVIS_DATA_DIR` when set (as `jarvis-storage` reads it), else
//! `Jarvis` under the system's local data folder. `JARVIS_PIPE` moves the
//! endpoint, a name on Windows and a path elsewhere; the shell's server
//! must read it the same way.

mod endpoint;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

pub use endpoint::{PIPE_ENV, Transport};

/// Opens the core's pipe.
///
/// # Errors
///
/// When Jarvis is not running, or its pipe cannot be opened; the message
/// names the endpoint and says that Jarvis is not running.
#[cfg(windows)]
pub async fn connect() -> anyhow::Result<Box<dyn Transport>> {
    windows::connect().await
}

/// Opens the core's pipe.
///
/// # Errors
///
/// When Jarvis is not running, or its pipe cannot be opened; the message
/// names the endpoint and says that Jarvis is not running.
#[cfg(unix)]
pub async fn connect() -> anyhow::Result<Box<dyn Transport>> {
    unix::connect().await
}
