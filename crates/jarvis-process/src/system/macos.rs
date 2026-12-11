//! macOS: a process group (Unix), started from the calling thread.

use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

pub(super) use crate::unix::{Group, on_drop};

/// Puts the child in its own group.
#[expect(
    clippy::unnecessary_wraps,
    reason = "Linux's wrap can fail; the call is one on every system"
)]
pub(super) fn wrap(command: &mut CommandWrap) -> io::Result<()> {
    crate::unix::wrap(command);
    Ok(())
}

/// Starts the child.
#[expect(
    clippy::unused_async,
    reason = "only Linux awaits, its starter thread; the call is one on every system"
)]
pub(super) async fn spawn(mut command: CommandWrap) -> io::Result<Box<dyn ChildWrapper>> {
    command.spawn()
}

/// Kills the child's whole group. A group already ending is not an error:
/// it is still waited for.
pub(super) fn kill(child: &mut dyn ChildWrapper) -> io::Result<()> {
    crate::unix::kill_group(child)
}
