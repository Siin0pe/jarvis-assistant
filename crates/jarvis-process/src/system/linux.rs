//! Linux: a process group (Unix), and a start from Jarvis's starter thread so
//! `PR_SET_PDEATHSIG` fires only when Jarvis ends (`linux.rs`).

use std::future::Future;
use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

use super::contract::System;

/// Linux's adapter.
pub(crate) struct Linux;

impl System for Linux {
    type Group = crate::unix::Group;

    /// Puts the child in its own group, dying with Jarvis.
    fn wrap(command: &mut CommandWrap) -> io::Result<()> {
        crate::unix::wrap(command);
        crate::linux::wrap(command)
    }

    /// Starts the child from the starter thread.
    fn spawn(
        command: CommandWrap,
    ) -> impl Future<Output = io::Result<Box<dyn ChildWrapper>>> + Send {
        crate::linux::spawn(command)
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
