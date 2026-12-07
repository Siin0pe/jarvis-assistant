//! What the core computes only for a visible HUD (spec §6.7, EF-13,
//! ENF-02): `hud.visibility` turns on, while the HUD is visible,
//! `telemetry.tick` every second and the sound levels of the orb
//! (`voice.level`); hidden, the core measures nothing for it.
//!
//! Each value of a tick is read where it is kept, and a value nobody
//! measured is `None`, never zero:
//! - the speed of the last answer, from the engine's `Done { usage }`
//!   (llama-server's `timings.predicted_per_second`), and the first word of
//!   the last turn, from `tts.started`, as `turn.ended` carries it: both kept
//!   by the [`Orchestrator`] ([`TurnMeasures`](crate::TurnMeasures));
//! - the context used, from the open session's last model request, and its
//!   size, from the active profile;
//! - the graphics card, from the system ([`GpuProbe`]).
//!
//! The levels come from the voice's `watch` channel, which keeps the latest
//! value only: a HUD slower than the voice skips levels, nothing queues.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::{Command, CommandOutcome, Event, GpuProbe, GpuSample, VoiceLink};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;
use crate::orchestrator::Orchestrator;

/// Time between two `telemetry.tick` (spec §6.7: every 1 s, only while the
/// HUD is visible).
pub const TELEMETRY_TICK: Duration = Duration::from_secs(1);

/// Turns the HUD's telemetry and sound levels on and off with its
/// visibility (`hud.visibility`).
pub struct Telemetry {
    sources: Arc<Sources>,
    /// The feed while the HUD is visible. An async lock, held while the
    /// voice is told: a show and a hide reach the voice in their order.
    feed: tokio::sync::Mutex<Option<Feed>>,
}

/// Where the values of a tick and the levels come from.
struct Sources {
    bus: EventBus,
    orchestrator: Arc<Orchestrator>,
    voice: Arc<dyn VoiceLink>,
    gpu: Arc<dyn GpuProbe>,
}

/// The tasks that run while the HUD is visible, stopped by `stop`.
struct Feed {
    stop: CancellationToken,
    ticks: JoinHandle<()>,
    levels: JoinHandle<()>,
}

impl std::fmt::Debug for Telemetry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Telemetry")
            .field("bus", &self.sources.bus)
            .finish_non_exhaustive()
    }
}

impl Telemetry {
    /// The telemetry of `orchestrator`'s turns, with `voice`'s levels and
    /// `gpu`'s measures, published on `bus`. The HUD counts as hidden until
    /// it says otherwise.
    #[must_use]
    pub fn new(
        bus: EventBus,
        orchestrator: Arc<Orchestrator>,
        voice: Arc<dyn VoiceLink>,
        gpu: Arc<dyn GpuProbe>,
    ) -> Self {
        Self {
            sources: Arc::new(Sources {
                bus,
                orchestrator,
                voice,
                gpu,
            }),
            feed: tokio::sync::Mutex::new(None),
        }
    }

    /// Handles `hud.visibility`; gives any other command back, as
    /// [`Orchestrator::try_handle`] does.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not `hud.visibility`.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::HudVisibility { visible } => {
                self.set_visible(visible).await;
                Ok(CommandOutcome::Accepted)
            }
            other => Err(other),
        }
    }

    /// Shown, starts the ticks (the first at once) and the levels; hidden,
    /// stops both and the voice's measure. Telling the same state twice
    /// changes nothing.
    pub async fn set_visible(&self, visible: bool) {
        let mut feed = self.feed.lock().await;
        match (visible, feed.take()) {
            (true, Some(running)) => *feed = Some(running),
            (true, None) => {
                self.sources.voice.report_levels(true).await;
                *feed = Some(self.start());
            }
            (false, Some(running)) => {
                running.stop.cancel();
                // Both end at their next wait, which the token races: no
                // event is published once they are joined.
                for task in [running.ticks, running.levels] {
                    if let Err(err) = task.await {
                        tracing::error!(error = %err, "a telemetry task failed");
                    }
                }
                self.sources.voice.report_levels(false).await;
            }
            (false, None) => {}
        }
    }

    /// Whether the HUD is visible, as last told.
    pub async fn visible(&self) -> bool {
        self.feed.lock().await.is_some()
    }

    fn start(&self) -> Feed {
        let stop = CancellationToken::new();
        let ticks = tokio::spawn(Arc::clone(&self.sources).ticks(stop.clone()));
        let levels = tokio::spawn(Arc::clone(&self.sources).levels(stop.clone()));
        Feed {
            stop,
            ticks,
            levels,
        }
    }
}

impl Sources {
    /// One `telemetry.tick` now, then every [`TELEMETRY_TICK`] until `stop`.
    /// A tick missed (a busy runtime) is skipped, not sent late in a burst.
    async fn ticks(self: Arc<Self>, stop: CancellationToken) {
        let mut interval = tokio::time::interval(TELEMETRY_TICK);
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                _ = interval.tick() => {}
            }
            let gpu = tokio::select! {
                () = stop.cancelled() => return,
                gpu = self.gpu.sample() => gpu,
            };
            self.bus.publish(None, self.tick(gpu));
        }
    }

    fn tick(&self, gpu: GpuSample) -> Event {
        let measures = self.orchestrator.measures();
        Event::TelemetryTick {
            vram_used_mib: gpu.vram_used_mib,
            vram_total_mib: gpu.vram_total_mib,
            gpu_percent: gpu.gpu_percent,
            tokens_per_second: measures.tokens_per_second,
            last_first_word_ms: measures.first_word_ms,
            context_used_tokens: measures.context_used_tokens,
            context_max_tokens: self.orchestrator.context_max_tokens(),
        }
    }

    /// Relays each new level as `voice.level` until `stop`. The voice
    /// updates them at most 30 times a second while reported.
    async fn levels(self: Arc<Self>, stop: CancellationToken) {
        let mut levels = self.voice.levels();
        // Only what changes from now on: the value from before the HUD was
        // shown is stale.
        levels.mark_unchanged();
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                changed = levels.changed() => {
                    if changed.is_err() {
                        // The voice is gone: no more levels to relay.
                        return;
                    }
                }
            }
            let level = *levels.borrow_and_update();
            self.bus.publish(
                None,
                Event::VoiceLevel {
                    input: level.input,
                    output: level.output,
                },
            );
        }
    }
}

/// A [`GpuProbe`] for a system whose reading is not built yet: every value
/// is unknown, and the HUD shows none. It says so once, at the first
/// reading.
#[derive(Debug, Default)]
pub struct UnreadGpu {
    said: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl GpuProbe for UnreadGpu {
    async fn sample(&self) -> GpuSample {
        if !self.said.swap(true, std::sync::atomic::Ordering::Relaxed) {
            tracing::info!("graphics card telemetry off: no system reading built yet");
        }
        GpuSample::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_unread_gpu_knows_no_value() {
        let gpu = UnreadGpu::default();
        assert_eq!(gpu.sample().await, GpuSample::default());
        assert_eq!(gpu.sample().await.vram_total_mib, None);
    }
}
