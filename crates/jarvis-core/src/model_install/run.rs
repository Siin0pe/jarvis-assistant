//! One run of the models' installation: reads what is missing, downloads the
//! models one at a time and reports their bytes every [`PROGRESS_TICK`], and
//! reports a panic as a failure (spec §6.6, §6.8; JAR-37).

use std::sync::Arc;

use jarvis_protocol::{
    InstallOutcome, InstallPhase, InstallProgress, ModelInstall, ModelItem, ModelItemStatus,
    NeededModel,
};
use parking_lot::Mutex;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use super::ready::language_ready;
use super::state::Shared;
use crate::telemetry::TELEMETRY_TICK;

/// Time between two progress reports of a download: the telemetry's tick
/// (spec §6.7, 1 s), so a lagging HUD finds at most one report a second in
/// the bus's 1,024 events. A model that starts, ends or fails is reported
/// at once. Proposed (JAR-37).
pub const PROGRESS_TICK: std::time::Duration = TELEMETRY_TICK;

/// Runs the installation in a task of its own and reports a panic as a
/// failure: the HUD never waits for a run that died.
pub(super) async fn supervise(shared: Arc<Shared>, token: CancellationToken) {
    let worker = tokio::spawn(run(Arc::clone(&shared), token.clone()));
    if let Err(err) = worker.await {
        tracing::error!(error = %err, "the models' installation stopped");
        end(&shared, &token, |install| {
            install.error = Some("the installation stopped unexpectedly".to_owned());
        });
    }
}

/// Ends `token`'s run: `ready` when every model is, `failed` otherwise.
fn end(shared: &Shared, token: &CancellationToken, change: impl FnOnce(&mut ModelInstall)) {
    let mut state = shared.state.lock();
    if token.is_cancelled() {
        return;
    }
    state.running = None;
    shared.apply(&mut state.install, |install| {
        change(install);
        install.remaining_ms = None;
        install.phase = if install.error.is_none()
            && install
                .items
                .iter()
                .all(|item| item.status == ModelItemStatus::Ready)
        {
            InstallPhase::Ready
        } else {
            InstallPhase::Failed
        };
    });
}

async fn run(shared: Arc<Shared>, token: CancellationToken) {
    if shared.state.lock().install.items.is_empty() {
        let needed = tokio::select! {
            () = token.cancelled() => return,
            needed = shared.store.needed() => needed,
        };
        match needed {
            Ok(needed) => {
                let checked = shared.update(&token, |install| {
                    install.items = needed.into_iter().map(item).collect();
                    install.phase = InstallPhase::Running;
                });
                if !checked {
                    return;
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "the models folder cannot be read");
                end(&shared, &token, |install| install.error = Some(err.reason));
                return;
            }
        }
    }
    let mut speed = Speed::new();
    let todo: Vec<usize> = shared
        .state
        .lock()
        .install
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.status != ModelItemStatus::Ready)
        .map(|(n, _)| n)
        .collect();
    for n in todo {
        if !install_one(&shared, n, &token, &mut speed).await {
            return;
        }
    }
    end(&shared, &token, |_| {});
}

/// Installs item `n`, reporting its bytes every [`PROGRESS_TICK`].
/// Returns `false` when the run was paused.
async fn install_one(
    shared: &Shared,
    n: usize,
    token: &CancellationToken,
    speed: &mut Speed,
) -> bool {
    let Some(model_id) = shared
        .state
        .lock()
        .install
        .items
        .get(n)
        .map(|item| item.model_id.clone())
    else {
        return true;
    };
    if !shared.update(token, |install| {
        if let Some(item) = install.items.get_mut(n) {
            item.status = ModelItemStatus::Downloading;
        }
    }) {
        return false;
    }
    let bytes = Arc::new(Bytes::default());
    let seen = Arc::clone(&bytes);
    let progress = move |now: InstallProgress| seen.saw(now);
    let install = shared
        .store
        .install(&model_id, &progress, token.child_token());
    tokio::pin!(install);
    let mut ticks = tokio::time::interval(PROGRESS_TICK);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ticks.reset();
    let outcome = loop {
        tokio::select! {
            outcome = &mut install => break outcome,
            _ = ticks.tick() => {
                let received = speed.received + bytes.received();
                shared.update(token, |install| {
                    bytes.write_to(install, n);
                    install.remaining_ms = speed.remaining_ms(received, left_to_receive(install));
                });
            }
        }
    };
    speed.received += bytes.received();
    match outcome {
        // A fact about the disk, reported even when the run was paused
        // meanwhile (an archive unpacks whatever the token says).
        Ok(InstallOutcome::Installed) => {
            mark_ready(shared, n);
            !token.is_cancelled()
        }
        Ok(InstallOutcome::Stopped) => false,
        Err(err) => {
            tracing::warn!(model = %model_id, error = %err, "a model could not be installed");
            shared.update(token, |install| {
                bytes.write_to(install, n);
                install.remaining_ms = None;
                if let Some(item) = install.items.get_mut(n) {
                    item.status = ModelItemStatus::Failed { reason: err.reason };
                }
            })
        }
    }
}

/// Reports item `n` installed, whatever run is under way, and tells the
/// hook when it is the language model or its vision projector.
fn mark_ready(shared: &Shared, n: usize) {
    let told = {
        let mut state = shared.state.lock();
        shared.apply(&mut state.install, |install| {
            install.remaining_ms = None;
            if let Some(item) = install.items.get_mut(n) {
                item.status = ModelItemStatus::Ready;
                item.done_bytes = item.total_bytes;
            }
        });
        language_ready(&state.install, n)
    };
    if let (Some(hook), Some((model_id, part, ready))) = (shared.ready.get(), told) {
        hook.ready(&model_id, part, &ready);
    }
}

/// What the store last reported of the model being installed; `None`
/// before its first report.
#[derive(Default)]
struct Bytes(Mutex<Option<InstallProgress>>);

impl Bytes {
    fn saw(&self, now: InstallProgress) {
        *self.0.lock() = Some(now);
    }

    /// Bytes received from the network for this model in this run.
    fn received(&self) -> u64 {
        self.0.lock().map_or(0, |now| now.received)
    }

    /// Sets item `n`'s bytes to the latest report, if any.
    fn write_to(&self, install: &mut ModelInstall, n: usize) {
        if let (Some(item), Some(now)) = (install.items.get_mut(n), *self.0.lock()) {
            item.done_bytes = now.on_disk.min(item.total_bytes);
        }
    }
}

/// Bytes still to receive in this run: the models waiting or downloading,
/// not those that failed (tried again only on request).
fn left_to_receive(install: &ModelInstall) -> u64 {
    install
        .items
        .iter()
        .filter(|item| {
            matches!(
                item.status,
                ModelItemStatus::Waiting | ModelItemStatus::Downloading
            )
        })
        .map(|item| item.total_bytes.saturating_sub(item.done_bytes))
        .sum()
}

/// The item of a model found by the store.
fn item(model: NeededModel) -> ModelItem {
    ModelItem {
        model_id: model.model_id,
        part: model.part,
        lang: model.lang,
        status: if model.installed {
            ModelItemStatus::Ready
        } else {
            ModelItemStatus::Waiting
        },
        done_bytes: if model.installed { model.size } else { 0 },
        total_bytes: model.size,
    }
}

/// The speed of a run: bytes received since it started, over its time.
/// The bytes a model already had on disk (a resume) took no time: they
/// are not counted.
struct Speed {
    started: Instant,
    /// Bytes received by the models this run already went through.
    received: u64,
}

impl Speed {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            received: 0,
        }
    }

    /// Time to receive `left` bytes, `received` having taken this run's
    /// time so far; `None` before any byte was received.
    fn remaining_ms(&self, received: u64, left: u64) -> Option<u64> {
        if received == 0 {
            return None;
        }
        let elapsed = self.started.elapsed().as_millis();
        u64::try_from(u128::from(left) * elapsed / u128::from(received)).ok()
    }
}
