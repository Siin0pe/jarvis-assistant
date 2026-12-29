//! The processor's load for the HUD's telemetry, and the processor and
//! memory the journey's machine step shows
//! ([`CpuProbe`](jarvis_protocol::CpuProbe)), read with `sysinfo`
//! on every system. The shell plugs [`SystemCpu`] into the core's
//! `Telemetry` and its journey.
//!
//! One `System` lives as long as Jarvis: `sysinfo` computes the load between
//! two refreshes of the same instance, and the telemetry's second is past its
//! `MINIMUM_CPU_UPDATE_INTERVAL` (200 ms). The processor and memory are read
//! once, by a `System` of their own. Every reading runs on the blocking
//! pool, and a value `sysinfo` does not give stays `None`, never zero.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{CpuProbe, Hardware, Processor};
use parking_lot::Mutex;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

/// Bytes in one MiB.
const MIB: u64 = 1024 * 1024;

/// The whole machine's load.
#[derive(Debug)]
pub(crate) struct SystemCpu {
    /// `None` on a system `sysinfo` cannot read.
    system: Arc<Mutex<Option<System>>>,
}

impl Default for SystemCpu {
    fn default() -> Self {
        Self {
            system: Arc::new(Mutex::new(opened(System::new()))),
        }
    }
}

/// What `sysinfo` opened, or `None` and a line in the log.
fn opened(system: Result<System, sysinfo::Error>) -> Option<System> {
    system
        .inspect_err(|err| tracing::warn!(error = %err, "the processor and memory cannot be read"))
        .ok()
}

#[async_trait]
impl CpuProbe for SystemCpu {
    async fn sample(&self) -> Option<f32> {
        let system = Arc::clone(&self.system);
        let read = tokio::task::spawn_blocking(move || {
            let mut system = system.lock();
            let system = system.as_mut()?;
            system.refresh_cpu_usage();
            // No processor listed: a system `sysinfo` cannot read, whose
            // global load would be a made-up zero.
            (!system.cpus().is_empty()).then(|| system.global_cpu_usage())
        });
        match read.await {
            Ok(load) => load,
            Err(err) => {
                tracing::warn!(error = %err, "the processor's load was not read");
                None
            }
        }
    }

    async fn hardware(&self) -> Hardware {
        match tokio::task::spawn_blocking(hardware).await {
            Ok(hardware) => hardware,
            Err(err) => {
                tracing::warn!(error = %err, "the processor and memory were not read");
                Hardware::default()
            }
        }
    }
}

/// The processor's name, cores and threads, and the machine's memory, as
/// `sysinfo` lists them: the name of its first processor (every one
/// carries the same), its physical cores, its logical processors, and the
/// total memory.
fn hardware() -> Hardware {
    let Some(system) = opened(System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    )) else {
        return Hardware::default();
    };
    let cpus = system.cpus();
    let name = cpus
        .first()
        .map(|cpu| cpu.brand().trim())
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    let cores = System::physical_core_count().ok().and_then(positive);
    let threads = positive(cpus.len());
    let processor = (name.is_some() || cores.is_some() || threads.is_some()).then_some(Processor {
        name,
        cores,
        threads,
        // The rule the voice already reads for its int8 kernels.
        avx2: Some(jarvis_voice::CpuFeatures::detect().avx2),
    });
    let memory_total_mib = u32::try_from(system.total_memory() / MIB)
        .ok()
        .filter(|&mib| mib > 0);
    Hardware {
        processor,
        memory_total_mib: memory_total_mib.map(jarvis_protocol::Mib::new),
    }
}

/// A count the system gave, `None` for zero: a list it could not read.
fn positive(count: usize) -> Option<u32> {
    u32::try_from(count).ok().filter(|&count| count > 0)
}

#[cfg(test)]
mod tests {
    use super::{CpuProbe, SystemCpu, positive};

    #[tokio::test]
    async fn the_machine_reads_its_processor_and_its_memory() {
        let hardware = SystemCpu::default().hardware().await;

        let processor = hardware.processor.expect("a processor to read");
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        // Every system CI runs on gives the logical processors; a runner's
        // limit on this process may give it fewer than the machine has.
        let read = processor.threads.expect("the threads to read");
        assert!(
            usize::try_from(read).expect("a count") >= threads,
            "{read} threads read, {threads} available"
        );
        if let Some(cores) = processor.cores {
            assert!(
                (1..=read).contains(&cores),
                "{cores} cores of {read} threads"
            );
        }
        assert!(
            processor
                .name
                .as_deref()
                .is_none_or(|name| !name.trim().is_empty()),
            "a name, or none: never blank"
        );
        // At least 256 MiB: a machine that runs these tests has that much,
        // and a reading in bytes or in GiB would miss it by far.
        let memory = hardware.memory_total_mib.expect("the memory to read");
        assert!((256..16_777_216).contains(&memory.get()), "{memory}");
    }

    #[test]
    fn a_count_of_zero_is_unknown() {
        assert_eq!(positive(0), None);
        assert_eq!(positive(32), Some(32));
    }

    #[tokio::test]
    async fn a_busy_processor_reads_its_share_of_the_load() {
        let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let cpu = SystemCpu::default();
        // The first reading only gives `sysinfo` its starting point: a
        // second one that ignored it would read its value, not the spin.
        assert!(cpu.sample().await.is_some(), "a processor to read");
        let end = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while std::time::Instant::now() < end {
            std::hint::spin_loop();
        }
        let load = cpu.sample().await.expect("a processor to read");
        // One thread spun the whole time: about one processor's share,
        // `100 / cpus`, not none and not a constant such as the whole
        // machine. The bounds leave room for the other tests of a loaded
        // runner; a machine with a single processor can only read its whole.
        let share = 100.0 / f32::from(u16::try_from(cpus).expect("fewer than 65,536 processors"));
        let (least, most) = if cpus > 1 {
            (share * 0.1, 100.0 - share * 0.1)
        } else {
            (50.0, 100.0)
        };
        assert!(
            (least..=most).contains(&load),
            "load: {load}, one of {cpus} processors (a share is {share})"
        );
    }
}
