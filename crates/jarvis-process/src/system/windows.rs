//! Windows: a job object holds the child and every process it starts, and
//! closing the job kills them all (`windows.rs`).

use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

/// Nothing is left once the leader is reaped: the job ends its processes.
#[derive(Debug)]
pub(super) struct Group;

impl Group {
    /// The child's job holds the rest.
    pub(super) fn new() -> Self {
        Self
    }

    /// Does nothing: the job kills what the child started.
    #[expect(
        clippy::unused_self,
        reason = "the same call as Unix's, which kills the rest of the group"
    )]
    pub(super) fn after_exit(&mut self, _child: &mut dyn ChildWrapper) {}
}

/// Puts the child in a job that kills it with Jarvis.
#[expect(
    clippy::unnecessary_wraps,
    reason = "Linux's wrap can fail; the call is one on every system"
)]
pub(super) fn wrap(command: &mut CommandWrap) -> io::Result<()> {
    crate::windows::wrap(command);
    Ok(())
}

/// Starts the child. `process-wrap` kills a process it could not put in its
/// job, so a failed start leaves none behind.
#[expect(
    clippy::unused_async,
    reason = "only Linux awaits, its starter thread; the call is one on every system"
)]
pub(super) async fn spawn(mut command: CommandWrap) -> io::Result<Box<dyn ChildWrapper>> {
    command.spawn()
}

/// Kills the child; the job takes the processes it started.
pub(super) fn kill(child: &mut dyn ChildWrapper) -> io::Result<()> {
    child.start_kill()
}

/// Does nothing more than `kill_on_drop`: dropping the job kills the rest.
pub(super) fn on_drop(_child: &mut dyn ChildWrapper) {}
