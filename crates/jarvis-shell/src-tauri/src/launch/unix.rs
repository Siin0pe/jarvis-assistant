//! Unix: the faster build replaces this process (`exec`), so the
//! application runs once.

use std::os::unix::process::CommandExt as _;
use std::path::Path;

/// Replaces this process with `program`, given this process's arguments;
/// returns only when it cannot start, with why.
pub(super) fn hand_over(program: &Path) -> std::io::Error {
    std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .exec()
}
