//! Linux and macOS: a child leads its own process group, so killing the
//! group kills it and every process it started.
//!
//! `process-wrap`'s `KillOnDrop` only sets tokio's `kill_on_drop`, which kills
//! the leader alone, and its group child kills the group on `start_kill` but
//! not on drop: the owner of the child calls [`kill_group`] when it drops it.
//!
//! The group outlives its leader while another member runs, and the group
//! child's `wait` returns once the leader exits: the owner calls
//! [`kill_group_after_exit`] right after it, so nothing the child started
//! keeps running. On Linux the parent-death signal is not inherited, so that
//! is the only thing that stops such a process.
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
/// new, unrelated group once the group is empty. Until the leader is reaped
/// the id cannot be reused.
///
/// A group that is already ending is not an error: `ESRCH` (no member left)
/// and `EPERM` (macOS refuses to signal a group whose only member is a
/// zombie) mean the same thing here.
///
/// # Errors
///
/// Any other [`io::Error`] of `killpg`.
pub(super) fn kill_group(child: &mut dyn ChildWrapper) -> io::Result<()> {
    if child.id().is_none() {
        return Ok(());
    }
    ignore_ending(child.start_kill())
}

/// Sends `SIGKILL` to what is left of the group of `child`, whose leader has
/// just been reaped.
///
/// Call it once, right after the wait that reaped the leader. POSIX does not
/// reuse a process group id while the group has a member: either a process
/// the child started still runs, and the id is still this group's, or the
/// group is empty and `killpg` fails with `ESRCH`, which is ignored. The
/// group child kept the id: `start_kill` does not need tokio's.
///
/// # Errors
///
/// Any other [`io::Error`] of `killpg`.
pub(super) fn kill_group_after_exit(child: &mut dyn ChildWrapper) -> io::Result<()> {
    ignore_ending(child.start_kill())
}

/// What is left to kill once the leader is reaped: the rest of its group,
/// killed once, as the group id may be reused later.
#[derive(Debug)]
pub(crate) struct Group {
    /// Whether the rest of the group was killed after the leader was reaped.
    killed: bool,
}

impl crate::system::contract::Group for Group {
    /// A group not killed yet.
    fn new() -> Self {
        Self { killed: false }
    }

    /// Kills what is left of `child`'s group, the first time it is called
    /// after the leader was reaped; a failure is logged.
    fn after_exit(&mut self, child: &mut dyn ChildWrapper) {
        if self.killed {
            return;
        }
        self.killed = true;
        if let Err(err) = kill_group_after_exit(child) {
            tracing::warn!(error = %err, "could not kill what the child started");
        }
    }
}

/// Kills `child`'s group when the child is dropped; a group already gone is
/// only noted.
pub(super) fn on_drop(child: &mut dyn ChildWrapper) {
    if let Err(err) = kill_group(child) {
        tracing::debug!(error = %err, "child group already gone");
    }
}

/// Turns the errors of a group that is already ending into success.
fn ignore_ending(killed: io::Result<()>) -> io::Result<()> {
    match killed {
        Err(err) if matches!(err.raw_os_error(), Some(libc::ESRCH | libc::EPERM)) => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::{ignore_ending, io};

    #[test]
    fn an_ending_group_is_not_an_error() {
        for errno in [libc::ESRCH, libc::EPERM] {
            let killed = ignore_ending(Err(io::Error::from_raw_os_error(errno)));
            assert!(killed.is_ok(), "{errno}");
        }
        let killed = ignore_ending(Err(io::Error::from_raw_os_error(libc::EINVAL)));
        assert!(killed.is_err());
    }
}
