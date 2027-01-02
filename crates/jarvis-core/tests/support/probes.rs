//! The probes and the voice doubles of the telemetry's tests.

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    AudioDevice, CoreSettings, CpuProbe, GpuProbe, GpuSample, GraphicsCard, Hardware, Lang,
    ListenState, NetworkProbe, TurnId, VoiceError, VoiceEvent, VoiceLevels, VoiceLink, VoiceMode,
};
use parking_lot::Mutex;
use tokio::sync::{mpsc, watch};

/// A card that reads the same values every time.
pub(crate) struct FixedGpu;

#[async_trait]
impl GpuProbe for FixedGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample {
            vram_used_mib: Some(jarvis_protocol::Mib::new(5_120)),
            vram_total_mib: Some(jarvis_protocol::Mib::new(8_188)),
            gpu_percent: Some(37.5),
            name: Some("NVIDIA GeForce RTX 4060".to_owned()),
        }
    }

    async fn card(&self) -> Option<GraphicsCard> {
        Some(GraphicsCard {
            backend: jarvis_protocol::GpuBackend::Cuda,
            name: Some("NVIDIA GeForce RTX 3060".to_owned()),
            vram_total_mib: Some(jarvis_protocol::Mib::new(8_188)),
            vram_free_mib: Some(jarvis_protocol::Mib::new(3_068)),
            driver_version: Some("580.65.06".to_owned()),
        })
    }
}

/// A machine whose card nobody reads: every value unknown.
pub(crate) struct NoGpu;

#[async_trait]
impl GpuProbe for NoGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }

    async fn card(&self) -> Option<GraphicsCard> {
        None
    }
}

/// A network the test cuts and brings back.
pub(crate) struct Network(pub(crate) Mutex<Option<bool>>);

impl Default for Network {
    fn default() -> Self {
        Self(Mutex::new(Some(true)))
    }
}

#[async_trait]
impl NetworkProbe for Network {
    async fn online(&self) -> Option<bool> {
        *self.0.lock()
    }
}

/// The mock voice, whose `report_levels` holds the call 100 ms once it has
/// told the voice: a caller can be dropped while it waits there.
pub(crate) struct HeldVoice(pub(crate) Arc<MockVoiceLink>);

#[async_trait]
impl VoiceLink for HeldVoice {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.0.speak(text, turn_id, lang).await
    }
    async fn end_turn(&self, turn_id: TurnId) {
        self.0.end_turn(turn_id).await;
    }
    async fn stop(&self) {
        self.0.stop().await;
    }
    async fn stop_turn(&self, turn_id: TurnId) {
        self.0.stop_turn(turn_id).await;
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        self.0.set_mode(mode).await
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.0.set_listen_state(state).await;
    }
    async fn push_to_talk(&self, pressed: bool, press: u32) {
        self.0.push_to_talk(pressed, press).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.0.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.0.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceError> {
        self.0.voices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.0.report_levels(enabled).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.0.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.0.take_events()
    }
}

/// A processor whose load reads 10, then 11, 12… at each call.
#[derive(Default)]
pub(crate) struct CountingCpu(AtomicU16);

#[async_trait]
impl CpuProbe for CountingCpu {
    async fn sample(&self) -> Option<f32> {
        Some(f32::from(10 + self.0.fetch_add(1, Ordering::Relaxed)))
    }

    async fn hardware(&self) -> Hardware {
        Hardware::default()
    }
}

/// A system that gives no load.
pub(crate) struct NoCpu;

#[async_trait]
impl CpuProbe for NoCpu {
    async fn sample(&self) -> Option<f32> {
        None
    }

    async fn hardware(&self) -> Hardware {
        Hardware::default()
    }
}
