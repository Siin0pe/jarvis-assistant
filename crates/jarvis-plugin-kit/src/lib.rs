//! Shared helpers of Jarvis's plugin servers: crash-safe file writes, the
//! plugin's own data folder and the MCP server on stdio.

#![forbid(unsafe_code)]
use std::fmt::Display;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rmcp::{ServerHandler, ServiceExt};

/// Replaces `path` with `bytes`, atomically, creating its folder.
///
/// The bytes go to a temporary file with a unique name in the same folder,
/// synced, then kept and renamed into place. `keep` clears the temporary
/// attribute `tempfile` sets on Windows, and `std::fs::rename` replaces a
/// file another program reads there, where `NamedTempFile::persist` is
/// refused.
///
/// # Errors
///
/// The system's reason when the folder cannot be created, the temporary file
/// cannot be written or synced, or the rename fails.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.is_empty() => folder,
        _ => Path::new("."),
    };
    fs::create_dir_all(folder)?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    let kept = temporary
        .into_temp_path()
        .keep()
        .map_err(|error| error.error)?;
    if let Err(source) = fs::rename(&kept, path) {
        if let Err(cleanup) = fs::remove_file(&kept) {
            drop(cleanup);
        }
        return Err(source);
    }
    Ok(())
}

/// The folder of a plugin's own data, `plugin-data/<plugin>/` under
/// `JARVIS_DATA_DIR` when set, else under the local data folder of `Jarvis`
/// (ADR-0012).
///
/// # Errors
///
/// The reason when the system reports no local data folder.
pub fn data_folder(plugin: &str) -> Result<PathBuf, String> {
    let data = match std::env::var_os("JARVIS_DATA_DIR") {
        Some(folder) if !folder.is_empty() => PathBuf::from(folder),
        _ => dirs::data_local_dir()
            .map(|base| base.join("Jarvis"))
            .ok_or_else(|| "the system reports no local data folder".to_owned())?,
    };
    Ok(data.join("plugin-data").join(plugin))
}

/// Starts `server` as an MCP server on stdin and stdout, and waits for its
/// end. `program` names the binary in the error output; an opening failure
/// prints its own reason, as a failed start or a bad end does.
pub async fn serve_stdio<S, E>(program: &str, server: Result<S, E>) -> ExitCode
where
    S: ServerHandler,
    E: Display,
{
    let server = match server {
        Ok(server) => server,
        Err(error) => return fail(program, &error.to_string()),
    };
    let running = match server.serve(rmcp::transport::stdio()).await {
        Ok(running) => running,
        Err(error) => return fail(program, &format!("could not start: {error}")),
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(error) => fail(program, &format!("ended badly: {error}")),
    }
}

#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
fn fail(program: &str, message: &str) -> ExitCode {
    eprintln!("{program}: {message}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::write_atomic;

    #[test]
    fn write_atomic_creates_the_folder_and_replaces_without_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("plugin-data").join("jarvis.test");
        let path = folder.join("notes.json");
        write_atomic(&path, b"first").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }
}
