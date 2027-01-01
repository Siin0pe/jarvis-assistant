//! The contract each system's adapter implements (ADR-0234).

use std::future::Future;
use std::io;
use std::process::ExitStatus;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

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

    /// Waits until the child, the program that was started, exits: what it
    /// started does not delay it.
    ///
    /// Cancel safe: a later call waits again.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the wait.
    fn wait(child: &mut dyn ChildWrapper) -> impl Future<Output = io::Result<ExitStatus>> + Send;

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
