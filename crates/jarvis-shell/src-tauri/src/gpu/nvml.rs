//! NVIDIA's NVML on Windows and Linux: the graphics card's
//! memory and load, through the driver's library, loaded when the first
//! reading asks for it.
//!
//! A machine without an NVIDIA card has no NVML library. The load fails
//! once, at debug, and every later reading answers `None` without trying
//! again and without logging every tick. NVML's calls block, so they run on
//! the blocking pool.

use std::sync::Arc;

use jarvis_protocol::{GpuBackend, GpuSample, GraphicsCard};
use nvml_wrapper::Nvml;
use tokio::sync::OnceCell;

/// NVML, initialized once; `None` once its library was not found or
/// refused to start.
#[derive(Debug, Default)]
pub(crate) struct NvmlProbe {
    nvml: OnceCell<Option<Arc<Nvml>>>,
}

impl NvmlProbe {
    /// A probe whose library is loaded at the first reading.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The driver's library, loaded at the first reading; `None` when it is
    /// absent or did not start, once and for every later reading.
    async fn nvml(&self) -> Option<Arc<Nvml>> {
        self.nvml
            .get_or_init(|| async {
                match tokio::task::spawn_blocking(Nvml::init).await {
                    Ok(Ok(nvml)) => Some(Arc::new(nvml)),
                    Ok(Err(err)) => {
                        tracing::debug!(error = %err, "NVML unavailable: no NVIDIA reading");
                        None
                    }
                    Err(err) => {
                        tracing::debug!(error = %err, "NVML initialization stopped");
                        None
                    }
                }
            })
            .await
            .clone()
    }

    /// The values of the NVIDIA card `index`, or `None` when NVML is absent,
    /// did not start or has no such card. NVML numbers the cards by their
    /// place on the PCI bus, as the model server is told to.
    pub(crate) async fn sample(&self, index: u32) -> Option<GpuSample> {
        let nvml = self.nvml().await?;
        match tokio::task::spawn_blocking(move || read(&nvml, index)).await {
            Ok(sample) => sample,
            Err(err) => {
                tracing::debug!(error = %err, "reading NVML stopped");
                None
            }
        }
    }

    /// The first NVIDIA card, its memory and its driver, or `None` when
    /// NVML is absent or lists no card.
    pub(crate) async fn card(&self) -> Option<GraphicsCard> {
        let nvml = self.nvml().await?;
        match tokio::task::spawn_blocking(move || read_card(&nvml)).await {
            Ok(card) => card,
            Err(err) => {
                tracing::debug!(error = %err, "reading the NVIDIA card stopped");
                None
            }
        }
    }
}

/// The card `index`. A value NVML does not give is `None`.
fn read(nvml: &Nvml, index: u32) -> Option<GpuSample> {
    let device = nvml.device_by_index(index).ok()?;
    let memory = device.memory_info().ok();
    let usage = device.utilization_rates().ok();
    if memory.is_none() && usage.is_none() {
        return None;
    }
    Some(GpuSample {
        vram_used_mib: memory
            .as_ref()
            .and_then(|memory| mib(memory.used))
            .map(jarvis_protocol::Mib::new),
        vram_total_mib: memory
            .as_ref()
            .and_then(|memory| mib(memory.total))
            .map(jarvis_protocol::Mib::new),
        gpu_percent: usage.and_then(|usage| percent(usage.gpu)),
        name: device.name().ok(),
    })
}

/// The first card NVML lists, with its memory and its system driver. A
/// value the driver does not give stays `None`.
fn read_card(nvml: &Nvml) -> Option<GraphicsCard> {
    if nvml.device_count().ok()? == 0 {
        return None;
    }
    let device = nvml.device_by_index(0).ok()?;
    Some(card(
        device.name().ok(),
        device.memory_info().ok().as_ref(),
        nvml.sys_driver_version().ok(),
    ))
}

/// The card in the protocol's shape: NVML's bytes become MiB, its free and
/// total memory keep their own fields, and a value the driver did not give
/// stays `None`.
fn card(
    name: Option<String>,
    memory: Option<&nvml_wrapper::struct_wrappers::device::MemoryInfo>,
    driver_version: Option<String>,
) -> GraphicsCard {
    GraphicsCard {
        backend: GpuBackend::Cuda,
        name,
        vram_total_mib: memory
            .as_ref()
            .and_then(|memory| mib(memory.total))
            .map(jarvis_protocol::Mib::new),
        vram_free_mib: memory
            .as_ref()
            .and_then(|memory| mib(memory.free))
            .map(jarvis_protocol::Mib::new),
        driver_version,
    }
}

/// Bytes to MiB; a value too large for the protocol's `u32` stays unknown.
fn mib(bytes: u64) -> Option<u32> {
    u32::try_from(bytes / (1024 * 1024)).ok()
}

/// A load of 0 to 100, which an NVML card reports. A number past 100 is
/// garbage, not a load.
fn percent(load: u32) -> Option<f32> {
    u8::try_from(load)
        .ok()
        .filter(|load| *load <= 100)
        .map(f32::from)
}

#[cfg(test)]
mod tests {
    use super::{NvmlProbe, OnceCell, card, mib, percent};

    #[tokio::test]
    async fn an_nvml_that_did_not_start_gives_no_value_every_time() {
        // What a machine without an NVIDIA card ends with: the load failed,
        // and no later reading asks the driver again.
        // `new_with` takes the cell's value as an `Option`: `None` would leave
        // the cell empty, and a machine with an NVIDIA card would load NVML.
        let probe = NvmlProbe {
            nvml: OnceCell::new_with(Some(None)),
        };
        assert!(probe.nvml.initialized());
        assert_eq!(probe.sample(0).await, None);
        assert_eq!(probe.sample(0).await, None);
        // The journey's machine step reads the same absent library: no card.
        assert_eq!(probe.card().await, None);
    }

    #[test]
    fn a_cards_free_and_total_memory_keep_their_own_fields() {
        // What `read_card` builds from the driver's answer: swapping free
        // and total would make the journey and the HUD lie about the card.
        let memory = nvml_wrapper::struct_wrappers::device::MemoryInfo {
            free: 3 * 1024 * 1024 * 1024,
            reserved: 0,
            total: 8 * 1024 * 1024 * 1024,
            used: 5 * 1024 * 1024 * 1024,
            version: 0,
        };

        let card = card(
            Some("NVIDIA GeForce RTX 3060".to_owned()),
            Some(&memory),
            Some("580.65.06".to_owned()),
        );

        assert_eq!(card.vram_total_mib, Some(jarvis_protocol::Mib::new(8_192)));
        assert_eq!(card.vram_free_mib, Some(jarvis_protocol::Mib::new(3_072)));
        assert_eq!(card.name.as_deref(), Some("NVIDIA GeForce RTX 3060"));
        assert_eq!(card.driver_version.as_deref(), Some("580.65.06"));
    }

    #[test]
    fn a_card_the_driver_barely_describes_keeps_what_it_gave() {
        let card = card(Some("NVIDIA".to_owned()), None, None);
        assert_eq!(card.vram_total_mib, None);
        assert_eq!(card.vram_free_mib, None);
        assert_eq!(card.driver_version, None);
    }

    #[test]
    fn a_memory_size_is_read_in_mib() {
        assert_eq!(mib(2 * 1024 * 1024), Some(2));
    }

    #[test]
    fn a_load_past_one_hundred_is_garbage() {
        assert_eq!(percent(37), Some(37.0));
        assert_eq!(percent(101), None);
    }
}
