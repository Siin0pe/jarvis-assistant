//! Starting the `llama-server` process, behind a trait so the supervision can
//! be tested without llama-server or a GPU.

use std::fmt;
use std::io;

use async_trait::async_trait;
use jarvis_process::{Child, Pipes, Program};

use crate::launch::{API_KEY_ENV, LaunchSpec};
use crate::server_log;

pub use jarvis_process::ProcessExit;

/// Starts the server process described by a [`LaunchSpec`].
#[async_trait]
pub trait Launcher: Send + Sync + fmt::Debug {
    /// Starts the process. It must not block until the model is loaded.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…).
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>>;
}

/// A running server process.
#[async_trait]
pub trait ServerProcess: Send + fmt::Debug {
    /// Waits until the process exits and says how it ended: its status for
    /// the logs, its last error line for the `down` reason only. Cancel safe:
    /// it can be raced in `select!`.
    async fn wait(&mut self) -> ProcessExit;
    /// Kills the process and waits until it has exited.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when the process cannot be killed.
    async fn kill(&mut self) -> io::Result<()>;
}

/// Starts the real `llama-server` as a child process that dies with Jarvis,
/// with every process it starts ([`jarvis_process`], which says how on each
/// system). Its standard output goes nowhere; llama.cpp writes its log to the
/// error output, which is read line by line: only the lines that say where the
/// model sits and how fast it answers reach Jarvis's log
/// ([`crate::server_log`], ADR-0088), as any other line may hold user
/// content. The last error line is kept for the `down` reason shown in the
/// HUD, apart from the exit status that the logs get.
#[derive(Debug, Default)]
pub struct SystemLauncher;

#[async_trait]
impl Launcher for SystemLauncher {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let program = Program {
            path: spec.program.clone(),
            args: spec.args.clone(),
            env: vec![(API_KEY_ENV.into(), spec.api_key.clone().into())],
        };
        Ok(Box::new(
            Child::spawn_reporting(program, Pipes::Drained, server_log::report).await?,
        ))
    }
}

/// The real `llama-server` child process.
#[async_trait]
impl ServerProcess for Child {
    async fn wait(&mut self) -> ProcessExit {
        Child::wait(self).await
    }

    async fn kill(&mut self) -> io::Result<()> {
        Child::kill(self).await
    }
}
