//! The contract every system's adapter keeps (ADR-0014): what [`Child`]
//! needs from the system to start, kill and drop a process with all it
//! started. Each adapter is a type implementing [`System`], in a file per
//! system; this module selects the one of the system being built, as
//! [`Current`]. Leaving out an operation fails that system's build, and a
//! system with no adapter fails with the error of `unsupported.rs`.
//!
//! [`Child`]: crate::Child

use std::future::Future;
use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod unsupported;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub(crate) use linux::Linux as Current;
#[cfg(target_os = "macos")]
pub(crate) use macos::MacOs as Current;
#[cfg(windows)]
pub(crate) use windows::Windows as Current;

/// What a system does to start, kill and drop a child with all it started.
pub(crate) trait System {
    /// What is left to kill once the child is reaped.
    type Group: Group;

    /// Adds the system's wrappers to `command`.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of a wrapper that cannot be set up.
    fn wrap(command: &mut CommandWrap) -> io::Result<()>;

    /// Starts `command`.
    ///
    /// Cancel safe: a start the caller stops waiting for is killed.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the start.
    fn spawn(
        command: CommandWrap,
    ) -> impl Future<Output = io::Result<Box<dyn ChildWrapper>>> + Send;

    /// Kills the child and what it started, without waiting. A child
    /// already ending is not an error: it is still waited for.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when the child cannot be killed.
    fn kill(child: &mut dyn ChildWrapper) -> io::Result<()>;

    /// Kills what `kill_on_drop` alone leaves when the child is dropped.
    fn on_drop(child: &mut dyn ChildWrapper);
}

/// What is left to kill once the child is reaped.
pub(crate) trait Group {
    /// Nothing killed yet.
    fn new() -> Self;

    /// Kills what is left of `child`'s processes, right after the wait that
    /// reaped it.
    fn after_exit(&mut self, child: &mut dyn ChildWrapper);
}
