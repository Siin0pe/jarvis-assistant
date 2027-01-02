//! Starting the `llama-server` process, behind a trait so the supervision can
//! be tested without llama-server or a GPU.

use std::fmt;
use std::io;
use std::path::Path;

use async_trait::async_trait;
use jarvis_process::{Child, Pipes, Program};

use crate::devices::{DeviceListing, LIST_ARGS, LIST_BYTES};
use crate::launch::{API_KEY_ENV, LaunchSpec};
use crate::server_log;

pub use jarvis_process::ProcessExit;

/// Makes CUDA number the cards by their place on the PCI bus, so `CUDA1` is
/// the same card in the listing, in the server and for NVML; its default
/// puts the fastest first (CUDA C++ Programming Guide, « Environment
/// Variables »).
const CUDA_ORDER: (&str, &str) = ("CUDA_DEVICE_ORDER", "PCI_BUS_ID");

/// Starts the server process described by a [`LaunchSpec`].
#[async_trait]
pub trait Launcher: Send + Sync + fmt::Debug {
    /// Starts the process. It must not block until the model is loaded.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…).
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>>;
    /// Runs `program` to print the devices it can compute on. Dropped, the
    /// run is killed.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of a run that could not start or did not succeed.
    async fn list_devices(&self, program: &Path) -> io::Result<DeviceListing>;
}

/// A running server process.
#[async_trait]
pub trait ServerProcess: Send + fmt::Debug {
    /// Its id for the system, by which the telemetry finds the card it
    /// computes on; `None` when it has none any more.
    fn id(&self) -> Option<u32>;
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
/// (`server_log`, ADR-0242), as any other line may hold user
/// content. The last error line is kept for the `down` reason shown in the
/// HUD, apart from the exit status that the logs get.
#[derive(Debug, Default)]
pub struct SystemLauncher;

#[async_trait]
impl Launcher for SystemLauncher {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let program = Program {
            // Copies: the spec is kept to launch again.
            path: spec.program.clone(),
            args: spec.args.clone(),
            env: vec![
                (API_KEY_ENV.into(), spec.api_key.clone().into()),
                (CUDA_ORDER.0.into(), CUDA_ORDER.1.into()),
            ],
            environment: jarvis_process::Environment::Inherited,
        };
        Ok(Box::new(
            Child::spawn_reporting(program, Pipes::Drained, server_log::report).await?,
        ))
    }

    async fn list_devices(&self, program: &Path) -> io::Result<DeviceListing> {
        let program = Program {
            // A copy: the program to run owns its path.
            path: program.to_owned(),
            args: LIST_ARGS.map(Into::into).to_vec(),
            env: vec![(CUDA_ORDER.0.into(), CUDA_ORDER.1.into())],
            environment: jarvis_process::Environment::Inherited,
        };
        let output = Child::output(program, LIST_BYTES).await?;
        if !output.status.success() {
            return Err(io::Error::other(output.status.to_string()));
        }
        Ok(DeviceListing {
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

/// The real `llama-server` child process.
#[async_trait]
impl ServerProcess for Child {
    fn id(&self) -> Option<u32> {
        Child::id(self)
    }

    async fn wait(&mut self) -> ProcessExit {
        Child::wait(self).await
    }

    async fn kill(&mut self) -> io::Result<()> {
        Child::kill(self).await
    }
}
