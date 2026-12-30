//! One run of the models' installation: reads what is missing, downloads the
//! models one at a time and reports their bytes every [`PROGRESS_TICK`], and
//! reports a panic as a failure (spec §6.6, §6.8).

use std::sync::Arc;

use jarvis_protocol::{
    InstallOutcome, InstallPhase, InstallProgress, ModelFailure, ModelInstall, ModelItem,
    ModelItemStatus, NeededModel,
};
use parking_lot::Mutex;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

use super::ready::{language_ready, listening_ready};
use super::state::Shared;
use crate::telemetry::TELEMETRY_TICK;

/// Time between two progress reports of a download: the telemetry's tick
/// (spec §6.7, 1 s), so a lagging HUD finds at most one report a second in
/// the bus's 1,024 events. A model that starts, ends or fails is reported
/// at once. A proposed value.
pub const PROGRESS_TICK: std::time::Duration = TELEMETRY_TICK;

/// Runs the installation in a task of its own and reports a panic as a
/// failure: the HUD never waits for a run that died.
pub(super) async fn supervise(shared: Arc<Shared>, token: CancellationToken) {
    let worker = tokio::spawn(run(Arc::clone(&shared), token.clone()));
    if let Err(err) = worker.await {
        tracing::error!(error = %err, "the models' installation stopped");
        end(&shared, &token, |install| {
            install.error = Some(ModelFailure::Other);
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
                end(&shared, &token, |install| install.error = Some(err.failure));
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
                    install.remaining_ms = speed
                        .remaining_ms(received, left_to_receive(install))
                        .map(jarvis_protocol::Millis::new);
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
                    item.status = ModelItemStatus::Failed {
                        failure: err.failure,
                    };
                }
            })
        }
    }
}

/// Reports item `n` installed, whatever run is under way, and tells the
/// hook when it is the language model or its vision projector, or the
/// voice when it is the last listening model.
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
        (
            language_ready(&state.install, n),
            listening_ready(&state.install, n),
        )
    };
    let (language, listening) = told;
    if let (Some(hook), Some((model_id, part, ready))) = (shared.ready.get(), language) {
        hook.ready(&model_id, part, &ready);
    }
    if let (Some(hook), true) = (shared.listening.get(), listening) {
        hook.ready();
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
        self.0.lock().map_or(0, |now| now.received.get())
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
        .map(|item| item.total_bytes.saturating_sub(item.done_bytes).get())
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
        done_bytes: if model.installed {
            model.size
        } else {
            jarvis_protocol::Bytes::new(0)
        },
        total_bytes: model.size,
    }
}

/// Time after which a speed sample weighs a tenth of a new one: the time
/// left follows the speed of the last seconds, not of the whole run, which
/// counted the short files, the connections and the unpacking of an
/// archive before the big model. indicatif's estimator, « a constant value
/// of 15 seconds for 90% weighting » (`EXPONENTIAL_WEIGHTING_SECONDS`,
/// console-rs/indicatif `src/state.rs`). Proposed.
const SPEED_WEIGHTING: std::time::Duration = std::time::Duration::from_secs(15);

/// The speed of a run, smoothed in time: each tick's bytes over its
/// duration, weighted by `0.1 ^ (age / SPEED_WEIGHTING)` (indicatif's
/// time-based exponential average, corrected by the sum of the weights so
/// that the first samples are not pulled to zero). Counts only the bytes
/// received: those a model already had on disk (a resume) took no time,
/// and the ticks before the first byte (reading the folder, connecting)
/// are not a speed. A tick with no byte after that (an archive unpacking,
/// a stall) is a speed of zero, so the time left grows.
struct Speed {
    /// Bytes received by the models this run already went through.
    received: u64,
    /// The last tick: when, and the run's bytes received then; `None`
    /// before the first.
    last: Option<(Instant, u64)>,
    /// Sum of the weighted speeds, in bytes per second, and of the weights.
    smoothed: f64,
    weights: f64,
}

impl Speed {
    fn new() -> Self {
        Self {
            received: 0,
            last: None,
            smoothed: 0.0,
            weights: 0.0,
        }
    }

    /// Takes a sample, `received` being the run's bytes received so far,
    /// and returns the time to receive `left` bytes; `None` before any
    /// speed is known.
    fn remaining_ms(&mut self, received: u64, left: u64) -> Option<u64> {
        let now = Instant::now();
        if let Some((then, before)) = self.last {
            let elapsed = now.duration_since(then).as_secs_f64();
            // No sample before the first byte: the time spent reading the
            // folder or connecting is not a speed.
            if received > 0 && elapsed > 0.0 {
                let speed = bytes_f64(received.saturating_sub(before)) / elapsed;
                let kept = 0.1_f64.powf(elapsed / SPEED_WEIGHTING.as_secs_f64());
                self.smoothed = self.smoothed * kept + speed * (1.0 - kept);
                self.weights = self.weights * kept + (1.0 - kept);
            }
        }
        self.last = Some((now, received));
        let speed = self.smoothed / self.weights;
        (self.weights > 0.0 && speed > 0.0).then(|| millis(bytes_f64(left) / speed))
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a byte count: a speed needs no more than 52 bits of it"
)]
fn bytes_f64(bytes: u64) -> f64 {
    bytes as f64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "seconds left, positive and finite, rounded to the millisecond; `as` saturates"
)]
fn millis(seconds: f64) -> u64 {
    (seconds * 1_000.0).round() as u64
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Speed;

    /// Feeds one tick a second, `received` being the run's total at each.
    async fn ticks(speed: &mut Speed, received: &[u64], left: u64) -> Option<u64> {
        let mut time_left = None;
        for &now in received {
            tokio::time::advance(Duration::from_secs(1)).await;
            time_left = speed.remaining_ms(now, left);
        }
        time_left
    }

    #[tokio::test(start_paused = true)]
    async fn a_steady_speed_gives_the_exact_time_left_from_the_first_bytes() {
        let mut speed = Speed::new();
        // Two ticks before any byte (the folder read, the connection):
        // no speed, and they do not slow the first estimate down.
        assert_eq!(ticks(&mut speed, &[0, 0], 9_000).await, None);
        assert_eq!(ticks(&mut speed, &[1_000], 9_000).await, Some(9_000));
        assert_eq!(
            ticks(&mut speed, &[2_000, 3_000, 4_000], 6_000).await,
            Some(6_000)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_time_left_follows_a_new_speed_within_the_weighting() {
        let mut speed = Speed::new();
        speed.remaining_ms(0, 0);
        // 60 s at 1,000 bytes a second (the small files), then 15 s at
        // 10,000 (the big model): the first speed weighs a tenth.
        let slow: Vec<u64> = (1..=60).map(|s| s * 1_000).collect();
        ticks(&mut speed, &slow, 0).await;
        let fast: Vec<u64> = (1..=15).map(|s| 60_000 + s * 10_000).collect();
        let time_left = ticks(&mut speed, &fast, 100_000).await;
        // The speed is 0.9 × 10,000 + 0.1 × about 1,000 (its own weight
        // corrected): about 9,100 bytes a second, about 11 s for 100,000
        // bytes. The run's average, 2,867 bytes a second, said 35 s.
        let time_left = time_left.unwrap();
        assert!((10_900..=11_100).contains(&time_left), "{time_left} ms");
    }

    #[tokio::test(start_paused = true)]
    async fn a_tick_without_bytes_after_the_first_ones_slows_the_estimate() {
        let mut speed = Speed::new();
        speed.remaining_ms(0, 0);
        let steady = ticks(&mut speed, &[1_000, 2_000, 3_000], 6_000)
            .await
            .unwrap();
        // An archive unpacking: nothing received for a second.
        let stalled = ticks(&mut speed, &[3_000], 6_000).await.unwrap();
        assert_eq!(steady, 6_000);
        assert!(stalled > steady, "{stalled} ms");
    }
}
