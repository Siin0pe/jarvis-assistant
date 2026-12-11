//! Shows a start failure to the user where nobody reads stderr.
//!
//! A release build on Windows has no console (`windows_subsystem =
//! "windows"`): an error returned by `main` would go nowhere, and an error
//! before the logs exist would leave no trace at all. There, the error is
//! shown in a native message box. Elsewhere, `main` prints it to stderr.

#[cfg(unix)]
#[path = "start_failure/unix.rs"]
mod system;
#[cfg(windows)]
#[path = "start_failure/windows.rs"]
mod system;

pub use system::show_start_failure;
