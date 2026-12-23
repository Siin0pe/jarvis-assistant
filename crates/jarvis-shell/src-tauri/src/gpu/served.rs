//! The card the model server computes on, for the probes that ask it.

use jarvis_model::{Device, LlamaServerManager, Placement, RunningServer};
use jarvis_protocol::{GpuBackend, GraphicsCard};

use super::nvml::NvmlProbe;

/// The card the language model can run on: the one llama-server's list gives,
/// with NVIDIA's driver when CUDA computes on it. When llama-server names no
/// dedicated card, NVIDIA's driver is asked: one too old for CUDA is what the
/// journey tells the user to update.
pub(crate) async fn card(nvml: &NvmlProbe, server: &LlamaServerManager) -> Option<GraphicsCard> {
    let Some(device) = server.best_device().await else {
        return nvml.card().await;
    };
    let driver = match device.id.backend {
        GpuBackend::Cuda => nvml.card().await.and_then(|card| card.driver_version),
        GpuBackend::Vulkan => None,
    };
    Some(described(device, driver))
}

fn described(device: Device, driver_version: Option<String>) -> GraphicsCard {
    GraphicsCard {
        name: Some(device.name),
        backend: device.id.backend,
        vram_total_mib: Some(device.total),
        vram_free_mib: Some(device.free),
        driver_version,
    }
}

/// The number of the NVIDIA card to read: the server's when CUDA computes,
/// the first one otherwise.
pub(crate) fn nvidia_index(running: Option<&RunningServer>) -> u32 {
    match running.and_then(|running| running.placement) {
        Some(Placement::Card(id)) if id.backend == GpuBackend::Cuda => id.index,
        Some(Placement::Card(_) | Placement::Processor) | None => 0,
    }
}

#[cfg(test)]
mod tests {
    use jarvis_model::{DeviceId, DeviceMemory};
    use jarvis_protocol::Mib;

    use super::*;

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
        assert_eq!(nvidia_index(Some(&on(card(GpuBackend::Cuda, 1)))), 1);
        // Vulkan's numbers are not NVIDIA's.
        assert_eq!(nvidia_index(Some(&on(card(GpuBackend::Vulkan, 1)))), 0);
        assert_eq!(nvidia_index(Some(&on(Placement::Processor))), 0);
        assert_eq!(nvidia_index(None), 0);
    }

    #[test]
    fn a_radeon_is_described_with_its_backend_and_its_memory() {
        let radeon = Device {
            id: DeviceId {
                backend: GpuBackend::Vulkan,
                index: 1,
            },
            name: "AMD Radeon RX 6800 XT".to_owned(),
            total: Mib::new(16_368),
            free: Mib::new(15_000),
            memory: DeviceMemory::Dedicated,
        };
        assert_eq!(
            described(radeon, None),
            GraphicsCard {
                name: Some("AMD Radeon RX 6800 XT".to_owned()),
                backend: GpuBackend::Vulkan,
                vram_total_mib: Some(Mib::new(16_368)),
                vram_free_mib: Some(Mib::new(15_000)),
                driver_version: None,
            }
        );
    }
}
