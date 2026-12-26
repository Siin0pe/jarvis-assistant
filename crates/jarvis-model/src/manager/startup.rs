//! One launch of llama-server, up to its first `/health` answer.

use jarvis_protocol::{LaunchSettings, ModelEndpoint, ModelError, ModelProfile};
use tokio_util::sync::CancellationToken;

use super::state::{Inner, Serving};
use crate::driver::driver_hint;
use crate::health;
use crate::launch::{LaunchSpec, new_api_key};
use crate::process::{ProcessExit, ServerProcess};

/// A launched server that answered `/health`.
#[derive(Debug)]
pub(super) struct Running {
    pub(super) process: Box<dyn ServerProcess>,
    pub(super) serving: Serving,
}

/// Why a launch did not reach `ready`.
#[derive(Debug, thiserror::Error)]
pub(super) enum LaunchFailure {
    /// Bad profile, busy port, or the process could not start.
    #[error("{0}")]
    Start(String),
    /// The process exited while loading. The message holds only its status:
    /// it is logged and returned by `start`; the error line goes only to the
    /// `down` reason (`down_reason`).
    #[error("llama-server exited while loading: {}", .0.status)]
    Exited(ProcessExit),
    /// `/health` did not answer within [`super::Timings::start_timeout`].
    #[error("{0}")]
    NotReady(String),
    /// Stopped by `stop` or a new `start`.
    #[error("cancelled")]
    Cancelled,
}

impl LaunchFailure {
    /// The reason shown in the HUD: the message, with the last error line of
    /// a process that exited. Published as `down`, never logged.
    pub(super) fn down_reason(&self) -> String {
        let last_error_line = match self {
            Self::Exited(exit) => exit.last_error_line.as_deref(),
            _ => None,
        };
        down_reason(&self.to_string(), last_error_line)
    }
}

/// `reason`, followed by the last error line of llama-server when there is
/// one. Only for the `down` state, never for a log (ADR-0013).
pub(super) fn down_reason(reason: &str, last_error_line: Option<&str>) -> String {
    // A missing or old NVIDIA driver is said in words: the status
    // is in `reason`, and the sentence holds none of the line.
    let hint = driver_hint(reason, last_error_line);
    let reason = match last_error_line {
        Some(line) => format!("{reason} ({line})"),
        None => reason.to_owned(),
    };
    match hint {
        Some(hint) => format!("{hint}. {reason}"),
        None => reason,
    }
}

impl From<LaunchFailure> for ModelError {
    fn from(failure: LaunchFailure) -> Self {
        match failure {
            LaunchFailure::NotReady(reason) => Self::NotReady(reason),
            LaunchFailure::Cancelled => Self::Cancelled,
            other => Self::Start(other.to_string()),
        }
    }
}

/// Launches llama-server for `profile` with a new key and waits until
/// `/health` answers. On any failure the process is killed.
pub(super) async fn launch_until_ready(
    inner: &Inner,
    profile: &ModelProfile,
    cancel: &CancellationToken,
) -> Result<Running, LaunchFailure> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(LaunchFailure::Cancelled),
        () = inner.list_devices() => {}
    }
    // Read after the wait: a choice made during it is this launch's. One made
    // later is told by `launched_with_other_settings`.
    let LaunchSettings {
        screen_reading,
        graphics,
    } = inner.settings_to_launch();
    let placement = inner.placement(graphics);
    let api_key = new_api_key()
        .map_err(|err| LaunchFailure::Start(format!("cannot create the api key: {err}")))?;
    // The model files' stats and the port's bind are blocking: on a slow
    // network share they would freeze a worker of the runtime, at each launch
    // and each restart. They run on the blocking pool, and `stop` cuts the
    // wait.
    let checking = tokio::task::spawn_blocking({
        let profile = profile.clone();
        let program = inner.config.binary.clone();
        let models_dir = inner.config.models_dir.clone();
        move || {
            let spec = LaunchSpec::new(&profile, screen_reading, &program, &models_dir, api_key)
                .map_err(|err| LaunchFailure::Start(err.to_string()))?
                .on(placement);
            ensure_port_free(spec.port)?;
            Ok::<LaunchSpec, LaunchFailure>(spec)
        }
    });
    let spec = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(LaunchFailure::Cancelled),
        checked = checking => checked.map_err(|err| {
            LaunchFailure::Start(format!("cannot check the launch: {err}"))
        })??,
    };

    let mut process = inner.launcher.launch(&spec).await.map_err(|err| {
        LaunchFailure::Start(format!("cannot launch {}: {err}", spec.program.display()))
    })?;

    let timings = inner.config.timings;
    let waited = tokio::time::timeout(timings.start_timeout, async {
        loop {
            tokio::select! {
                biased;
                () = cancel.cancelled() => return Err(LaunchFailure::Cancelled),
                exit = process.wait() => return Err(LaunchFailure::Exited(exit)),
                () = tokio::time::sleep(timings.start_poll) => {
                    // Raced with the token too, so `stop` never waits for a check.
                    tokio::select! {
                        biased;
                        () = cancel.cancelled() => return Err(LaunchFailure::Cancelled),
                        checked = health::probe(&inner.client, &spec.base_url, timings.start_poll) => {
                            if checked.is_ok() {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    })
    .await;

    let failure = match waited {
        Ok(Ok(())) => {
            return Ok(Running {
                serving: Serving {
                    endpoint: ModelEndpoint {
                        base_url: spec.base_url,
                        api_key: Some(spec.api_key),
                    },
                    process_id: process.id(),
                    placement,
                },
                process,
            });
        }
        Ok(Err(failure)) => failure,
        Err(_) => LaunchFailure::NotReady(format!(
            "/health did not answer within {} s",
            timings.start_timeout.as_secs()
        )),
    };
    kill(&mut *process).await;
    Err(failure)
}

/// Kills `process`; a failure is only logged, there is nothing else to do.
pub(super) async fn kill(process: &mut dyn ServerProcess) {
    if let Err(err) = try_kill(process).await {
        tracing::warn!(error = %err, "cannot kill llama-server");
    }
}

/// Kills `process`, returning its failure so a caller that owes the user an
/// answer can report it instead of claiming the server stopped.
pub(super) async fn try_kill(process: &mut dyn ServerProcess) -> Result<(), ModelError> {
    process
        .kill()
        .await
        .map_err(|err| ModelError::Stop(format!("cannot kill llama-server: {err}")))
}

/// Refuses a port already taken: another server there could answer
/// `/health` in place of ours.
fn ensure_port_free(port: u16) -> Result<(), LaunchFailure> {
    std::net::TcpListener::bind(("127.0.0.1", port))
        .map(drop)
        .map_err(|err| LaunchFailure::Start(format!("port {port} is not free: {err}")))
}
