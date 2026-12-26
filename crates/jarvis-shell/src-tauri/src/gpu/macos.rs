//! macOS' graphics card reading: not built yet. Metal's
//! `MTLDevice.recommendedMaxWorkingSetSize` and `currentAllocatedSize`
//! could report it; until then every value stays `None` and the HUD shows
//! none. This is a follow-up, noted in `docs/architecture.md`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use jarvis_model::LlamaServerManager;
use jarvis_protocol::{GpuProbe, GpuSample, GraphicsCard};

/// macOS' probe: no value, and one debug line saying why.
#[derive(Debug, Default)]
pub(crate) struct Probe {
    said: AtomicBool,
}

impl Probe {
    /// The probe of the machine's card. The model server is not asked: its
    /// builds for macOS compute with Metal, which Jarvis does not read.
    pub(crate) fn new(_server: Arc<LlamaServerManager>) -> Self {
        Self::default()
    }
}

#[async_trait]
impl GpuProbe for Probe {
    async fn sample(&self) -> GpuSample {
        if !self.said.swap(true, Ordering::Relaxed) {
            tracing::debug!("graphics card telemetry off on macOS: its reading is a follow-up");
        }
        GpuSample::default()
    }

    /// No card to read on macOS: neither CUDA nor Vulkan runs there.
    async fn card(&self) -> Option<GraphicsCard> {
        None
    }
}
