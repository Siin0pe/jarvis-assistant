//! Linux: a process group (Unix), and a start from Jarvis's starter thread so
//! `PR_SET_PDEATHSIG` fires only when Jarvis ends (`linux.rs`).

use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

pub(super) use crate::unix::{Group, on_drop};

/// Puts the child in its own group, dying with Jarvis.
pub(super) fn wrap(command: &mut CommandWrap) -> io::Result<()> {
    crate::unix::wrap(command);
    crate::linux::wrap(command)
}

/// Starts the child from the starter thread.
pub(super) async fn spawn(command: CommandWrap) -> io::Result<Box<dyn ChildWrapper>> {
    crate::linux::spawn(command).await
}

/// Kills the child's whole group. A group already ending is not an error:
/// it is still waited for.
pub(super) fn kill(child: &mut dyn ChildWrapper) -> io::Result<()> {
    crate::unix::kill_group(child)
}
