//! `gio`, `GLib`'s launcher: it opens what the desktop's menu and file
//! manager open, the way they do.

use std::ffi::OsStr;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::process::{Command, Stdio};

use super::environment::{image, leave_image};

const LAUNCHER: &str = "gio";

/// Runs `gio action target` and waits for it: it returns once it has
/// launched.
///
/// # Errors
///
/// `gio` is missing, or could not launch.
pub(super) fn launch(action: &str, target: &OsStr) -> io::Result<()> {
    let mut command = Command::new(LAUNCHER);
    command
        .arg(action)
        .arg(target)
        // Its own process group: Jarvis kills the plugin's when it ends, and
        // what is opened must live on.
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(image) = image() {
        leave_image(&mut command, &image, std::env::vars_os());
    }
    let status = command
        .status()
        .map_err(|error| io::Error::new(error.kind(), format!("{LAUNCHER}: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{LAUNCHER} {action}: {status}")))
    }
}
