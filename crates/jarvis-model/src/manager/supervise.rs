//! The supervision task: brings the server up, watches it, and restarts it
//! after a crash or when it stops answering (ENF-05).

use std::sync::Arc;

use jarvis_protocol::{ModelError, ModelHealth, ModelProfile};
use tokio::sync::oneshot;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use super::startup::{LaunchFailure, Running, down_reason, kill, launch_until_ready};
use super::state::Inner;
use crate::health;

/// Runs until cancelled or until the restarts are used up (`down`). The
/// first launch's outcome goes to `started`, the caller of `start`.
pub(super) async fn run(
    inner: Arc<Inner>,
    profile: ModelProfile,
    cancel: CancellationToken,
    started: oneshot::Sender<Result<(), ModelError>>,
) {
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
            return;
        }
    };
    inner.ready(running.endpoint.clone());
    if started.send(Ok(())).is_err() {
        tracing::debug!("the server is ready after its caller stopped waiting");
    }

    let max_restarts = inner.config.timings.max_restarts;
    let mut restarts = 0_u32;
    loop {
        let Some(mut failure) = monitor(&inner, &mut running, &cancel, &mut restarts).await else {
            return;
        };
        // Only the reason: llama-server's error line never goes to a log.
        tracing::warn!(reason = %failure.reason, "llama-server failed");
        loop {
            if restarts >= max_restarts {
                inner.publish(ModelHealth::Down {
                    reason: format!("{}; gave up after {restarts} restarts", failure.down_reason),
                });
                return;
            }
            restarts += 1;
            tracing::info!(attempt = restarts, "restarting llama-server");
            inner.publish(ModelHealth::Starting);
            match launch_until_ready(&inner, &profile, &cancel).await {
                Ok(relaunched) => {
                    running = relaunched;
                    inner.ready(running.endpoint.clone());
                    break;
                }
                Err(LaunchFailure::Cancelled) => return,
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
    /// error line of a process that exited. Never logged (ADR-0013).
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
/// cancelled, after killing it.
async fn monitor(
    inner: &Inner,
    running: &mut Running,
    cancel: &CancellationToken,
    restarts: &mut u32,
) -> Option<Failure> {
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
                kill(&mut *running.process).await;
                return None;
            }
            exit = running.process.wait() => {
                let reason = format!("llama-server exited: {}", exit.status);
                return Some(Failure {
                    down_reason: down_reason(&reason, exit.last_error_line.as_deref()),
                    reason,
                });
            }
            _ = checks.tick() => {
                if ready_since.elapsed() >= timings.stable_after {
                    *restarts = 0;
                }
                // Raced with the token too: a frozen server must not delay `stop`.
                let checked = tokio::select! {
                    biased;
                    () = cancel.cancelled() => {
                        kill(&mut *running.process).await;
                        return None;
                    }
                    checked = health::probe(
                        &inner.client,
                        &running.endpoint.base_url,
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
                            kill(&mut *running.process).await;
                            return Some(Failure::new(format!(
                                "llama-server stopped answering ({failures} failed checks): {reason}"
                            )));
                        }
                    }
                }
            }
        }
    }
}
