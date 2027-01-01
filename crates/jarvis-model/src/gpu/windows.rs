//! Windows' graphics card counters, through [`wmi`](super::wmi): the card
//! Vulkan computes on, whatever its vendor.

use jarvis_protocol::GpuSample;

use super::latest::Latest;
use super::{served, wmi};
use crate::manager::RunningServer;

/// Windows' own counters, kept between two readings.
#[derive(Debug)]
pub(super) struct Counters {
    latest: Latest,
}

impl Default for Counters {
    fn default() -> Self {
        Self {
            latest: Latest::new(wmi::read),
        }
    }
}

impl Counters {
    /// The card of `running` when Vulkan computes; nothing otherwise, for
    /// NVML alone reads the card of CUDA. Needs a tokio runtime.
    pub(super) fn sample(&self, running: Option<RunningServer>) -> GpuSample {
        if served::nvidia_index(running.as_ref()).is_some() {
            return GpuSample::default();
        }
        let Some(RunningServer {
            process_id: Some(process),
            dedicated,
            card,
            ..
        }) = running
        else {
            return GpuSample::default();
        };
        let reading = self.latest.of(process);
        GpuSample {
            vram_used_mib: reading.used,
            vram_total_mib: dedicated,
            gpu_percent: reading.percent,
            name: card,
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{GpuBackend, Mib};

    use super::{Counters, GpuSample, Latest, RunningServer};
    use crate::devices::{DeviceId, Placement};

    fn on(placement: Placement) -> RunningServer {
        RunningServer {
            process_id: Some(42),
            placement: Some(placement),
            dedicated: Some(Mib::new(16_368)),
            card: Some("A card".to_owned()),
        }
    }

    #[tokio::test]
    async fn only_the_card_vulkan_computes_on_is_read() {
        let counters = Counters {
            latest: Latest::new(|_process| None),
        };
        let card = |backend| on(Placement::Card(DeviceId { backend, index: 0 }));
        for other in [
            None,
            Some(on(Placement::Processor)),
            Some(card(GpuBackend::Cuda)),
        ] {
            assert_eq!(counters.sample(other), GpuSample::default());
        }
        let vulkan = counters.sample(Some(card(GpuBackend::Vulkan)));
        assert_eq!(vulkan.vram_total_mib, Some(Mib::new(16_368)));
        assert_eq!(vulkan.name.as_deref(), Some("A card"));
    }
}
