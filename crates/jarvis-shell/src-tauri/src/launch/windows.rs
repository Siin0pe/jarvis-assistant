//! Windows: no `exec`, so the faster build runs as a child to its end, and
//! this process leaves with its exit code.

use std::path::Path;

/// Runs `program` with this process's arguments, waits for it, and leaves
/// with its exit code (1 when it cannot be read); returns only when it
/// cannot start, with why.
pub(super) fn hand_over(program: &Path) -> std::io::Error {
    match std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .spawn()
    {
        Ok(mut child) => {
            let code = child.wait().ok().and_then(|status| status.code());
            std::process::exit(code.unwrap_or(1));
        }
        Err(error) => error,
    }
}
