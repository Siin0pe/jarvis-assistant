//! Windows: a job object holds the child and every process it starts, and
//! closing the job kills them all (`windows.rs`).

use std::future::{self, Future};
use std::io;

use process_wrap::tokio::{ChildWrapper, CommandWrap};

use super::contract::{Group, System};

/// Windows's adapter.
pub(crate) struct Windows;

/// Nothing is left once the child is reaped: the job ends its processes.
#[derive(Debug)]
pub(crate) struct Job;

impl Group for Job {
    /// The child's job holds the rest.
    fn new() -> Self {
        Self
    }

    /// Does nothing: the job kills what the child started.
    fn after_exit(&mut self, _child: &mut dyn ChildWrapper) {}
}

impl System for Windows {
    type Group = Job;

    /// Puts the child in a job that kills it with Jarvis.
    fn wrap(command: &mut CommandWrap) -> io::Result<()> {
        crate::windows::wrap(command);
        Ok(())
    }

    /// Starts the child at once. `process-wrap` kills a process it could not
    /// put in its job, so a failed start leaves none behind.
    fn spawn(
        mut command: CommandWrap,
    ) -> impl Future<Output = io::Result<Box<dyn ChildWrapper>>> + Send {
        future::ready(command.spawn())
    }

    /// Kills the child; the job takes the processes it started.
    fn kill(child: &mut dyn ChildWrapper) -> io::Result<()> {
        child.start_kill()
    }

    /// Does nothing more than `kill_on_drop`: dropping the job kills the rest.
    fn on_drop(_child: &mut dyn ChildWrapper) {}
}
