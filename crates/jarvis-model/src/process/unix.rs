//! Linux and macOS: llama-server leads its own process group, so killing the
//! group kills it and every process it started.
//!
//! `process-wrap`'s `KillOnDrop` only sets tokio's `kill_on_drop`, which kills
//! the leader alone, and its group child kills the group on `start_kill` but
//! not on drop: the owner of the child calls [`kill_group`] when it drops it.
//!
//! Windows' `CREATE_NO_WINDOW` has no equivalent here: a program started on
//! Linux or macOS opens no terminal window, it inherits the parent's terminal
//! if any, and its output goes to the pipes Jarvis reads.

use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap, ProcessGroup};

/// Puts the process at the head of a new process group.
pub(super) fn wrap(command: &mut CommandWrap) {
    command.wrap(ProcessGroup::leader());
}

/// Sends `SIGKILL` to the whole group of `child`, without waiting.
///
/// Does nothing once the leader has been reaped (tokio then forgets its id):
/// the group id is the leader's process id, which the system may give to a
/// new, unrelated group after that. Until then the id cannot be reused.
///
/// # Errors
///
/// The [`io::Error`] of `killpg`.
pub(super) fn kill_group(child: &mut dyn ChildWrapper) -> io::Result<()> {
    if child.id().is_none() {
        return Ok(());
    }
    child.start_kill()
}
