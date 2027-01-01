//! The supervision task: brings the server up, watches it, and restarts it
//! after a crash, when it stops answering (ENF-05) or when it stays silent on
//! a request.

use std::sync::Arc;

use jarvis_protocol::{ModelError, ModelHealth, ModelProfile};
use tokio::sync::oneshot;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use super::startup::{LaunchFailure, Running, down_reason, launch_until_ready, try_kill};
use super::state::Inner;
use crate::health;

/// Runs until cancelled or until the restarts are used up (`down`). The
/// first launch's outcome goes to `started`, the caller of `start`. A process
/// that cannot be killed ends the task with [`ModelError::Stop`], so `stop`
/// reports it rather than claiming the server stopped.
pub(super) async fn run(
    inner: Arc<Inner>,
    profile: ModelProfile,
    cancel: CancellationToken,
    started: oneshot::Sender<Result<(), ModelError>>,
) -> Result<(), ModelError> {
    let mut running = match launch_until_ready(&inner, &profile, &cancel).await {
        Ok(running) => running,
        Err(failure) => {
            if !matches!(failure, LaunchFailure::Cancelled) {
                inner.publish(ModelHealth::Down {
                    reason: failure.down_reason(),
                });
            }
            if started.send(Err(failure.into())).is_err() {
                tracing::debug!("the start failed after its caller stopped waiting");
            }
            return Ok(());
        }
    };
    inner.ready(running.serving.clone());
    if started.send(Ok(())).is_err() {
        tracing::debug!("the server is ready after its caller stopped waiting");
    }

    let max_restarts = inner.config.timings.max_restarts;
    let mut restarts = 0_u32;
    loop {
        let Some(mut failure) = monitor(&inner, &mut running, &cancel, &mut restarts).await? else {
            return Ok(());
        };
        // Only the reason: llama-server's error line never goes to a log.
        tracing::warn!(reason = %failure.reason, "llama-server failed");
        loop {
            if restarts >= max_restarts {
                inner.publish(ModelHealth::Down {
                    reason: format!("{}; gave up after {restarts} restarts", failure.down_reason),
                });
                return Ok(());
            }
            restarts += 1;
            tracing::info!(attempt = restarts, "restarting llama-server");
            inner.publish(ModelHealth::Starting);
            match launch_until_ready(&inner, &profile, &cancel).await {
                Ok(relaunched) => {
                    running = relaunched;
                    inner.ready(running.serving.clone());
                    break;
                }
                Err(LaunchFailure::Cancelled) => return Ok(()),
                Err(relaunch) => {
                    tracing::warn!(reason = %relaunch, "llama-server restart failed");
                    failure = Failure {
                        reason: relaunch.to_string(),
                        down_reason: relaunch.down_reason(),
                    };
                }
            }
        }
    }
}

/// Why a server must be restarted.
struct Failure {
    /// For the logs: never holds llama-server's output.
    reason: String,
    /// For the `down` state shown in the HUD: the reason, with the last
    /// error line of a process that exited. Never logged (ADR-0242).
    down_reason: String,
}

impl Failure {
    /// A reason that holds no output of llama-server.
    fn new(reason: String) -> Self {
        Self {
            down_reason: reason.clone(),
            reason,
        }
    }
}

/// Watches a ready server. Returns why it must be restarted, or `None` once
/// cancelled, after killing it. A kill that fails is returned as
/// [`ModelError::Stop`]: the process may still run.
async fn monitor(
    inner: &Inner,
    running: &mut Running,
    cancel: &CancellationToken,
    restarts: &mut u32,
) -> Result<Option<Failure>, ModelError> {
    let timings = inner.config.timings;
    let ready_since = Instant::now();
    let mut failures = 0_u32;
    let mut checks = tokio::time::interval_at(
        Instant::now() + timings.health_interval,
        timings.health_interval,
    );
    checks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            () = cancel.cancelled() => {
                try_kill(&mut *running.process).await?;
                return Ok(None);
            }
            () = running.serving.silent.cancelled() => return restart_silent(inner, running).await,
            exit = running.process.wait() => {
                let reason = format!("llama-server exited: {}", exit.status);
                return Ok(Some(Failure {
                    down_reason: down_reason(&reason, exit.last_error_line.as_deref()),
                    reason,
                }));
            }
            _ = checks.tick() => {
                if ready_since.elapsed() >= timings.stable_after {
                    *restarts = 0;
                }
                // Raced with the token too: a frozen server must not delay `stop`.
                let checked = tokio::select! {
                    biased;
                    () = cancel.cancelled() => {
                        try_kill(&mut *running.process).await?;
                        return Ok(None);
                    }
                    () = running.serving.silent.cancelled() => {
                        return restart_silent(inner, running).await;
                    }
                    checked = health::probe(
                        &inner.client,
                        &running.serving.endpoint.base_url,
                        timings.health_interval,
                    ) => checked,
                };
                match checked {
                    Ok(()) => {
                        if failures > 0 {
                            inner.publish(ModelHealth::Ready);
                        }
                        failures = 0;
                    }
                    Err(reason) => {
                        failures += 1;
                        inner.publish(ModelHealth::Degraded { reason: reason.clone() });
                        if failures >= timings.max_health_failures {
                            let reason = format!(
                                "llama-server stopped answering ({failures} failed checks): {reason}"
                            );
                            kill_given_up(inner, running, &reason).await?;
                            return Ok(Some(Failure::new(reason)));
                        }
                    }
                }
            }
        }
    }
}

/// Kills a server that stayed silent on a request, its endpoint already
/// withdrawn.
async fn restart_silent(
    inner: &Inner,
    running: &mut Running,
) -> Result<Option<Failure>, ModelError> {
    let reason = "llama-server gave nothing to a request".to_owned();
    kill_given_up(inner, running, &reason).await?;
    Ok(Some(Failure::new(reason)))
}

/// Kills a server given up on for `reason`, to launch it again. A failed kill
/// ends the task, so it is published as `down`, which the user can leave:
/// nothing else would end `degraded` or `starting`.
async fn kill_given_up(
    inner: &Inner,
    running: &mut Running,
    reason: &str,
) -> Result<(), ModelError> {
    if let Err(error) = try_kill(&mut *running.process).await {
        tracing::warn!(%reason, %error, "llama-server failed and cannot be killed");
        inner.publish(ModelHealth::Down {
            reason: error.to_string(),
        });
        return Err(error);
    }
    Ok(())
}
