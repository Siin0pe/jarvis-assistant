//! Windows' graphics card reading: NVIDIA's NVML for the card CUDA computes
//! on, Windows' own counters ([`wmi`](super::wmi)) for the one Vulkan
//! computes on, whatever its vendor.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_model::{LlamaServerManager, Placement, RunningServer};
use jarvis_protocol::{GpuBackend, GpuProbe, GpuSample, GraphicsCard};

use super::latest::Latest;
use super::nvml::NvmlProbe;
use super::{served, wmi};

/// Windows' probe, for the card the model server says it is on.
#[derive(Debug)]
pub(crate) struct Probe {
    nvml: NvmlProbe,
    counters: Latest,
    server: Arc<LlamaServerManager>,
}

impl Probe {
    /// The probe of the machine's cards, `server` saying which one it is
    /// on.
    pub(crate) fn new(server: Arc<LlamaServerManager>) -> Self {
        Self {
            nvml: NvmlProbe::new(),
            counters: Latest::new(wmi::read),
            server,
        }
    }
}

#[async_trait]
impl GpuProbe for Probe {
    async fn sample(&self) -> GpuSample {
        let running = self.server.running();
        if let Some(RunningServer {
            process_id: Some(process),
            placement: Some(Placement::Card(id)),
            dedicated,
            card,
        }) = &running
            && id.backend == GpuBackend::Vulkan
        {
            let reading = self.counters.of(*process);
            return GpuSample {
                vram_used_mib: reading.used,
                vram_total_mib: *dedicated,
                gpu_percent: reading.percent,
                name: card.clone(),
            };
        }
        self.nvml
            .sample(served::nvidia_index(running.as_ref()))
            .await
            .unwrap_or_default()
    }

    async fn card(&self) -> Option<GraphicsCard> {
        served::card(&self.nvml, &self.server).await
    }
}
