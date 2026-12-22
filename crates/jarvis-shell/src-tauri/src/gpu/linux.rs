//! Linux's graphics card reading: NVIDIA through NVML when its
//! driver is loaded, AMD's counters under `/sys/class/drm` otherwise.
//!
//! Another vendor's card, or a machine without one, gives `None`: the
//! reading of a driver that exposes no such counter is not built.

use std::path::PathBuf;

use async_trait::async_trait;
use jarvis_protocol::{GpuProbe, GpuSample, NvidiaCard};

use super::{nvml::NvmlProbe, sysfs};

/// Linux's probe: NVML for an NVIDIA card, the kernel's counters for AMD.
#[derive(Debug)]
pub(crate) struct Probe {
    /// `None` in a test that reads a folder, so no driver is looked for.
    nvml: Option<NvmlProbe>,
    /// `/sys/class/drm` on a machine, a temporary folder in a test.
    drm: PathBuf,
}

pub(crate) fn configured(_: &jarvis_model::LlamaServerConfig) -> std::sync::Arc<Probe> {
    std::sync::Arc::new(Probe::new())
}

impl Probe {
    /// The probe of the machine's cards.
    pub(crate) fn new() -> Self {
        Self {
            nvml: Some(NvmlProbe::new()),
            drm: PathBuf::from("/sys/class/drm"),
        }
    }

    /// The probe of the cards under `drm`, without looking for a driver.
    #[cfg(test)]
    pub(crate) fn at(drm: PathBuf) -> Self {
        Self { nvml: None, drm }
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
        if let Some(nvml) = &self.nvml
            && let Some(sample) = nvml.sample().await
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

    /// The CUDA build runs on an NVIDIA card alone: AMD's counters are for
    /// the telemetry, not a tier.
    async fn card(&self) -> Option<NvidiaCard> {
        match &self.nvml {
            Some(nvml) => nvml.card().await,
            None => None,
        }
    }
}
