//! Linux's graphics card reading: NVIDIA through NVML when its driver is
//! loaded and Vulkan does not compute, AMD's counters under `/sys/class/drm`
//! otherwise.
//!
//! Another vendor's card, or a machine without one, gives `None`: the
//! reading of a driver that exposes no such counter is not built.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_model::LlamaServerManager;
use jarvis_protocol::{GpuProbe, GpuSample, GraphicsCard};

use super::nvml::NvmlProbe;
use super::{served, sysfs};

/// Linux's probe: NVML for an NVIDIA card, the kernel's counters for AMD.
#[derive(Debug)]
pub(crate) struct Probe {
    /// NVIDIA's driver and the model server, which says its card. `None` in
    /// a test that reads a folder, so no driver is looked for.
    cards: Option<(NvmlProbe, Arc<LlamaServerManager>)>,
    /// `/sys/class/drm` on a machine, a temporary folder in a test.
    drm: PathBuf,
}

impl Probe {
    /// The probe of the machine's cards, `server` saying which one it is
    /// on.
    pub(crate) fn new(server: Arc<LlamaServerManager>) -> Self {
        Self {
            cards: Some((NvmlProbe::new(), server)),
            drm: PathBuf::from("/sys/class/drm"),
        }
    }

    /// The probe of the cards under `drm`, without looking for a driver.
    #[cfg(test)]
    pub(crate) fn at(drm: PathBuf) -> Self {
        Self { cards: None, drm }
    }

    /// The folder this probe reads, for a test of the shell's wiring.
    #[cfg(test)]
    pub(crate) fn drm(&self) -> &std::path::Path {
        &self.drm
    }
}

#[async_trait]
impl GpuProbe for Probe {
    async fn sample(&self) -> GpuSample {
        if let Some((nvml, server)) = &self.cards
            && let Some(index) = served::nvidia_index(server.running().as_ref())
            && let Some(sample) = nvml.sample(index).await
        {
            return sample;
        }
        let drm = self.drm.clone();
        match tokio::task::spawn_blocking(move || sysfs::sample(&drm)).await {
            Ok(sample) => sample,
            Err(err) => {
                tracing::debug!(error = %err, "reading the card's counters stopped");
                GpuSample::default()
            }
        }
    }

    async fn card(&self) -> Option<GraphicsCard> {
        let (nvml, server) = self.cards.as_ref()?;
        served::card(nvml, server).await
    }
}
