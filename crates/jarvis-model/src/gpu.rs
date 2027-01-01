//! The graphics card's reading for the HUD's telemetry
//! ([`GpuProbe`](jarvis_protocol::GpuProbe)): NVIDIA's
//! NVML on Windows and Linux, the system's own counters for a card Vulkan
//! computes on (WMI on Windows, `/sys/class/drm` on Linux), and no reading
//! on macOS yet.
//!
//! The model server says which card that is ([`RunningServer`](crate::RunningServer)), so on a
//! machine with several the HUD shows the one the model is on. On Linux,
//! Vulkan's card is not found by its number: the AMD card with the most
//! memory is read.
//!
//! [`SystemGpu`] holds all that is the same everywhere, and the shell plugs
//! it into the core's `Telemetry`. Each system's submodule (`windows`,
//! `linux`, `macos`), compiled only there, gives the one thing that differs:
//! the `Counters` of a card NVML does not read.
//!
//! Every call that may block, NVML's and the kernel counter files', runs on
//! the blocking pool, and a value the system does not give stays `None`,
//! never a made-up zero.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{GpuProbe, GpuSample, GraphicsCard};

use crate::manager::LlamaServerManager;
use nvml::NvmlProbe;

// Declared apart for the other systems, whose tests run these two: cargo-modules
// drops a module whose `cfg` names `test`, and `check-module-cycles.mjs` would
// read what they give `windows` and `wmi` as imports of this module.
#[cfg(windows)]
mod counters;
#[cfg(all(test, not(windows)))]
mod counters;
#[cfg(windows)]
mod latest;
#[cfg(all(test, not(windows)))]
mod latest;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod nvml;
mod served;
#[cfg(target_os = "linux")]
mod sysfs;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod wmi;

#[cfg(target_os = "linux")]
use linux::Counters;
#[cfg(target_os = "macos")]
use macos::Counters;
#[cfg(windows)]
use windows::Counters;

/// The probe of the graphics card the model server computes on.
#[derive(Debug)]
pub struct SystemGpu {
    nvidia: NvmlProbe,
    counters: Arc<Counters>,
    server: Arc<LlamaServerManager>,
}

impl SystemGpu {
    /// The probe of the machine's cards, `server` saying which one it is on.
    pub fn new(server: Arc<LlamaServerManager>) -> Self {
        Self {
            nvidia: NvmlProbe::new(),
            counters: Arc::default(),
            server,
        }
    }
}

#[async_trait]
impl GpuProbe for SystemGpu {
    async fn sample(&self) -> GpuSample {
        let running = self.server.running();
        if let Some(index) = served::nvidia_index(running.as_ref())
            && let Some(sample) = self.nvidia.sample(index).await
        {
            return sample;
        }
        let counters = Arc::clone(&self.counters);
        match tokio::task::spawn_blocking(move || counters.sample(running)).await {
            Ok(sample) => sample,
            Err(err) => {
                tracing::debug!(error = %err, "reading the card's counters stopped");
                GpuSample::default()
            }
        }
    }

    async fn card(&self) -> Option<GraphicsCard> {
        served::card(&self.nvidia, &self.server).await
    }
}
