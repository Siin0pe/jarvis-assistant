//! macOS: a process group (Unix), started from the calling thread.

use std::future::{self, Future};
use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

use super::contract::System;

/// macOS's adapter.
pub(crate) struct MacOs;

impl System for MacOs {
    type Group = crate::unix::Group;

    /// Puts the child in its own group.
    fn wrap(command: &mut CommandWrap) -> io::Result<()> {
        crate::unix::wrap(command);
        Ok(())
    }

    /// Starts the child at once: nothing is awaited.
    fn spawn(
        mut command: CommandWrap,
    ) -> impl Future<Output = io::Result<Box<dyn ChildWrapper>>> + Send {
        future::ready(command.spawn())
    }

    /// Kills the child's whole group.
    fn kill(child: &mut dyn ChildWrapper) -> io::Result<()> {
        crate::unix::kill_group(child)
    }

    /// Kills the child's whole group.
    fn on_drop(child: &mut dyn ChildWrapper) {
        crate::unix::on_drop(child);
    }
}
