//! Starting the `llama-server` process, behind a trait so the supervision can
//! be tested without llama-server or a GPU.

use std::fmt;
use std::io;

use async_trait::async_trait;
use jarvis_process::{Child, Pipes, Program};

use crate::launch::{API_KEY_ENV, LaunchSpec};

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
/// system). Its output is read and thrown away, never logged (ADR-0013):
/// until the S1 spike (JAR-41) shows llama-server never prints prompts, its
/// output may hold user content. The last error line is kept for the `down`
/// reason shown in the HUD, apart from the exit status that the logs get.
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
        let child = Child::spawn(program, Pipes::Drained).await?;
        Ok(Box::new(SystemProcess(child)))
    }
}

/// The real `llama-server` child process.
#[derive(Debug)]
struct SystemProcess(Child);

#[async_trait]
impl ServerProcess for SystemProcess {
    async fn wait(&mut self) -> ProcessExit {
        self.0.wait().await
    }

    async fn kill(&mut self) -> io::Result<()> {
        self.0.kill().await
    }
}
