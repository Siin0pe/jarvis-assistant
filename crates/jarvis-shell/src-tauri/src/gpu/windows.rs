//! Windows' graphics card reading (JAR-166): NVIDIA's NVML when its driver
//! is loaded.
//!
//! A card of another vendor gives `None`: its reading (DXGI's
//! `QueryVideoMemoryInfo` and PDH's "GPU Engine" counters) is a follow-up,
//! and a made-up zero would lie about a card the HUD could show.

use async_trait::async_trait;
use jarvis_protocol::{GpuProbe, GpuSample, NvidiaCard};

use super::nvml::NvmlProbe;

/// Windows' probe: NVML for an NVIDIA card, nothing for another vendor yet.
#[derive(Debug)]
pub(crate) struct Probe {
    nvml: NvmlProbe,
}

impl Probe {
    /// The probe of the machine's card.
    pub(crate) fn new() -> Self {
        Self {
            nvml: NvmlProbe::new(),
        }
    }
}

#[async_trait]
impl GpuProbe for Probe {
    async fn sample(&self) -> GpuSample {
        self.nvml.sample().await.unwrap_or_default()
    }

    async fn card(&self) -> Option<NvidiaCard> {
        self.nvml.card().await
    }
}
