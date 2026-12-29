//! The graphics card's reading for the HUD's telemetry
//! ([`GpuProbe`](jarvis_protocol::GpuProbe)): NVIDIA's
//! NVML on Windows and Linux, the system's own counters for a card Vulkan
//! computes on (WMI on Windows, `/sys/class/drm` on Linux), and no reading
//! on macOS yet.
//!
//! The model server says which card that is ([`RunningServer`](jarvis_model::RunningServer)), so on a
//! machine with several the HUD shows the one the model is on. On Linux,
//! Vulkan's card is not found by its number: the AMD card with the most
//! memory is read.
//!
//! Each system's adapter sits in its own submodule, compiled only there:
//! `windows`, `linux` and `macos`; the core never names a system. The shell
//! plugs [`system`]'s probe into the core's `Telemetry`.
//!
//! Every call that may block, NVML's and the kernel counter files', runs on
//! the blocking pool, and a value the system does not give stays `None`,
//! never a made-up zero.

use std::sync::Arc;

use jarvis_model::LlamaServerManager;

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
#[cfg(any(windows, target_os = "linux"))]
mod nvml;
#[cfg(any(windows, target_os = "linux"))]
mod served;
#[cfg(target_os = "linux")]
mod sysfs;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod wmi;

#[cfg(target_os = "linux")]
pub(crate) use linux::Probe as SystemGpu;
#[cfg(target_os = "macos")]
pub(crate) use macos::Probe as SystemGpu;
#[cfg(windows)]
pub(crate) use windows::Probe as SystemGpu;

/// The graphics card's probe of this system, wired into the core's
/// telemetry by [`Jarvis::assemble`](crate::Jarvis::assemble).
pub(crate) fn system(server: Arc<LlamaServerManager>) -> Arc<SystemGpu> {
    Arc::new(SystemGpu::new(server))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test setup outside #[test] functions")]

    use std::fs;
    use std::path::Path;

    use super::{Arc, LlamaServerManager, SystemGpu, system};
    use jarvis_model::LlamaServerConfig;
    use jarvis_protocol::{GpuProbe, GpuSample};
    use tempfile::tempdir;

    /// A card whose files hold `used`, `total` and `busy`, under `drm`.
    fn card(drm: &Path, used: &str, total: &str, busy: &str) {
        let device = drm.join("card0").join("device");
        fs::create_dir_all(&device).unwrap();
        fs::write(device.join("mem_info_vram_used"), used).unwrap();
        fs::write(device.join("mem_info_vram_total"), total).unwrap();
        fs::write(device.join("gpu_busy_percent"), busy).unwrap();
    }

    #[test]
    fn the_shell_wires_the_systems_own_reader() {
        let server = LlamaServerManager::new(LlamaServerConfig::new("llama-server", "models"));
        // `Jarvis::assemble` hands `system()` to the core's telemetry: the
        // real adapter, pointed at the kernel's own folder, not a stand-in.
        assert_eq!(
            system(Arc::new(server.unwrap())).drm(),
            Path::new("/sys/class/drm")
        );
    }

    #[tokio::test]
    async fn the_probe_the_shell_wires_reads_a_cards_values() {
        let drm = tempdir().unwrap();
        card(drm.path(), "2147483648\n", "8589934592\n", "37\n");
        // What `Jarvis::assemble` plugs in, pointed at a folder instead of
        // `/sys/class/drm` so the values are known.
        let probe: Arc<dyn GpuProbe> = Arc::new(SystemGpu::at(drm.path().to_path_buf()));
        assert_eq!(
            probe.sample().await,
            GpuSample {
                vram_used_mib: Some(jarvis_protocol::Mib::new(2_048)),
                vram_total_mib: Some(jarvis_protocol::Mib::new(8_192)),
                gpu_percent: Some(37.0),
                name: None,
            }
        );
    }

    #[tokio::test]
    async fn a_probe_without_a_card_gives_all_none() {
        let drm = tempdir().unwrap();
        let probe: Arc<dyn GpuProbe> = Arc::new(SystemGpu::at(drm.path().to_path_buf()));
        assert_eq!(probe.sample().await, GpuSample::default());
    }
}
