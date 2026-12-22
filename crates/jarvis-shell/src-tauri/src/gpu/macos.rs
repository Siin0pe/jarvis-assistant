//! macOS' graphics card reading: not built yet. Metal's
//! `MTLDevice.recommendedMaxWorkingSetSize` and `currentAllocatedSize`
//! could report it; until then every value stays `None` and the HUD shows
//! none. This is a follow-up, noted in `docs/architecture.md`.

use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use jarvis_protocol::{GpuProbe, GpuSample, NvidiaCard};

/// macOS' probe: no value, and one debug line saying why.
#[derive(Debug, Default)]
pub(crate) struct Probe {
    said: AtomicBool,
}

pub(crate) fn configured(_: &jarvis_model::LlamaServerConfig) -> std::sync::Arc<dyn GpuProbe> {
    std::sync::Arc::new(Probe::new())
}

impl Probe {
    /// The probe of the machine's card.
    pub(crate) fn new() -> Self {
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

    /// No NVIDIA card to read on macOS: the CUDA build does not run there.
    async fn card(&self) -> Option<NvidiaCard> {
        None
    }
}
