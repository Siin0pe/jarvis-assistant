//! NVIDIA's NVML on Windows and Linux (JAR-166): the graphics card's
//! memory and load, through the driver's library, loaded when the first
//! reading asks for it.
//!
//! A machine without an NVIDIA card has no NVML library. The load fails
//! once, at debug, and every later reading answers `None` without trying
//! again and without logging every tick. NVML's calls block, so they run on
//! the blocking pool.

use std::sync::Arc;

use jarvis_protocol::{GpuSample, NvidiaCard};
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

    /// The first NVIDIA card's values, or `None` when NVML is absent or
    /// did not start.
    pub(crate) async fn sample(&self) -> Option<GpuSample> {
        let nvml = self.nvml().await?;
        match tokio::task::spawn_blocking(move || read(&nvml)).await {
            Ok(sample) => sample,
            Err(err) => {
                tracing::debug!(error = %err, "reading NVML stopped");
                None
            }
        }
    }

    /// The first NVIDIA card, its memory and its driver, or `None` when
    /// NVML is absent or lists no card (JAR-262).
    pub(crate) async fn card(&self) -> Option<NvidiaCard> {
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

/// The first card NVML lists. A value it does not give is `None`.
fn read(nvml: &Nvml) -> Option<GpuSample> {
    if nvml.device_count().ok()? == 0 {
        return None;
    }
    let device = nvml.device_by_index(0).ok()?;
    let memory = device.memory_info().ok();
    let usage = device.utilization_rates().ok();
    if memory.is_none() && usage.is_none() {
        return None;
    }
    Some(GpuSample {
        vram_used_mib: memory.as_ref().and_then(|memory| mib(memory.used)),
        vram_total_mib: memory.as_ref().and_then(|memory| mib(memory.total)),
        gpu_percent: usage.and_then(|usage| percent(usage.gpu)),
    })
}

/// The first card NVML lists, with its memory and its system driver. A
/// value the driver does not give stays `None`.
fn read_card(nvml: &Nvml) -> Option<NvidiaCard> {
    if nvml.device_count().ok()? == 0 {
        return None;
    }
    let device = nvml.device_by_index(0).ok()?;
    let memory = device.memory_info().ok();
    Some(NvidiaCard {
        name: device.name().ok(),
        vram_total_mib: memory.as_ref().and_then(|memory| mib(memory.total)),
        vram_free_mib: memory.as_ref().and_then(|memory| mib(memory.free)),
        driver_version: nvml.sys_driver_version().ok(),
    })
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
    use super::*;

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
        assert_eq!(probe.sample().await, None);
        assert_eq!(probe.sample().await, None);
        // The journey's machine step reads the same absent library: no card.
        assert_eq!(probe.card().await, None);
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
