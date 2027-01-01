//! The card the model server computes on, for the probes that ask it.

use jarvis_protocol::{GpuBackend, GraphicsCard};

use super::nvml::NvmlProbe;
use crate::devices::{Device, Placement};
use crate::manager::{LlamaServerManager, RunningServer};

/// The card the language model can run on: the one llama-server's list gives,
/// with NVIDIA's driver when it is an NVIDIA card. When llama-server names no
/// dedicated card, NVIDIA's driver is asked.
pub(crate) async fn card(nvml: &NvmlProbe, server: &LlamaServerManager) -> Option<GraphicsCard> {
    let nvidia = nvml.card().await;
    match server.best_device().await {
        Some(device) => Some(described(device, nvidia)),
        None => nvidia,
    }
}

/// `device`, with the driver of `nvidia` when that is the same card. A driver
/// too old for CUDA leaves the card to Vulkan: only its version tells the
/// journey to have it updated. The names say it is the same card, so the
/// advice never shows for an AMD card beside an NVIDIA one.
fn described(device: Device, nvidia: Option<GraphicsCard>) -> GraphicsCard {
    let driver_version = nvidia
        .filter(|card| {
            device.id.backend == GpuBackend::Cuda || card.name.as_deref() == Some(&device.name)
        })
        .and_then(|card| card.driver_version);
    GraphicsCard {
        name: Some(device.name),
        backend: device.id.backend,
        vram_total_mib: Some(device.total),
        vram_free_mib: Some(device.free),
        driver_version,
    }
}

/// The number of the NVIDIA card whose readings are the model's card's: the
/// server's when CUDA computes, the first one when the processor does or
/// nothing says. `None` when Vulkan computes: its numbers are not NVIDIA's,
/// and its card may be another vendor's.
pub(crate) fn nvidia_index(running: Option<&RunningServer>) -> Option<u32> {
    match running.and_then(|running| running.placement) {
        Some(Placement::Card(id)) => (id.backend == GpuBackend::Cuda).then_some(id.index),
        Some(Placement::Processor) | None => Some(0),
    }
}

#[cfg(test)]
mod tests {
    use crate::devices::{DeviceId, DeviceMemory};
    use jarvis_protocol::Mib;

    use super::{
        Device, GpuBackend, GraphicsCard, Placement, RunningServer, described, nvidia_index,
    };

    fn on(placement: Placement) -> RunningServer {
        RunningServer {
            process_id: Some(42),
            placement: Some(placement),
            dedicated: None,
            card: None,
        }
    }

    #[test]
    fn the_nvidia_card_read_is_the_servers() {
        let card = |backend, index| Placement::Card(DeviceId { backend, index });
        assert_eq!(nvidia_index(Some(&on(card(GpuBackend::Cuda, 1)))), Some(1));
        // Vulkan's numbers are not NVIDIA's.
        assert_eq!(nvidia_index(Some(&on(card(GpuBackend::Vulkan, 1)))), None);
        assert_eq!(nvidia_index(Some(&on(Placement::Processor))), Some(0));
        assert_eq!(nvidia_index(None), Some(0));
    }

    fn device(backend: GpuBackend, name: &str) -> Device {
        Device {
            id: DeviceId { backend, index: 1 },
            name: name.to_owned(),
            total: Mib::new(16_368),
            free: Mib::new(15_000),
            memory: DeviceMemory::Dedicated,
        }
    }

    /// What NVML says of an RTX 4080 with a driver older than CUDA needs.
    fn old_nvidia() -> GraphicsCard {
        GraphicsCard {
            name: Some("NVIDIA GeForce RTX 4080".to_owned()),
            backend: GpuBackend::Cuda,
            vram_total_mib: Some(Mib::new(16_376)),
            vram_free_mib: None,
            driver_version: Some("570.86".to_owned()),
        }
    }

    #[test]
    fn a_radeon_is_described_with_its_backend_and_its_memory() {
        let radeon = || device(GpuBackend::Vulkan, "AMD Radeon RX 6800 XT");
        let expected = GraphicsCard {
            name: Some("AMD Radeon RX 6800 XT".to_owned()),
            backend: GpuBackend::Vulkan,
            vram_total_mib: Some(Mib::new(16_368)),
            vram_free_mib: Some(Mib::new(15_000)),
            driver_version: None,
        };
        assert_eq!(described(radeon(), None), expected);
        // The NVIDIA card beside it lends it no driver.
        assert_eq!(described(radeon(), Some(old_nvidia())), expected);
    }

    #[test]
    fn an_nvidia_card_left_to_vulkan_keeps_the_driver_that_is_too_old() {
        for backend in [GpuBackend::Vulkan, GpuBackend::Cuda] {
            let card = described(
                device(backend, "NVIDIA GeForce RTX 4080"),
                Some(old_nvidia()),
            );
            assert_eq!(card.backend, backend);
            assert_eq!(card.driver_version.as_deref(), Some("570.86"));
        }
    }
}
