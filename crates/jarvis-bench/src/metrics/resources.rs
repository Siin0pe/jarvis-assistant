//! CPU and memory of the bench process and CPU of the machine, sampled
//! during a measure.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// What the process and the machine used during a measure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceStats {
    /// Samples taken.
    pub samples: usize,
    /// Mean CPU of the process, in % of one logical core (200 is two full
    /// cores).
    pub cpu_mean_percent: f64,
    /// Highest CPU of the process over one sample, same unit.
    pub cpu_peak_percent: f64,
    /// Mean CPU of the whole machine, in % of all its cores: the background
    /// load plus the process.
    pub machine_cpu_mean_percent: f64,
    /// Resident memory when the measure started, in MiB.
    pub rss_start_mib: f64,
    /// Highest resident memory, in MiB.
    pub rss_peak_mib: f64,
}

/// Samples the current process in a thread until [`ResourceMonitor::stop`].
#[derive(Debug)]
pub struct ResourceMonitor {
    stop: Sender<()>,
    handle: JoinHandle<ResourceStats>,
}

/// Error of the resource monitor.
#[derive(Debug, thiserror::Error)]
pub enum ResourceError {
    /// The system does not give the process or its id.
    #[error("the process cannot be read")]
    Reading(#[from] sysinfo::Error),
    /// The sampling thread did not start.
    #[error("sampling thread")]
    Spawn(#[source] std::io::Error),
    /// The sampling thread panicked.
    #[error("the sampling thread panicked")]
    Panicked,
}

const MIB: f64 = 1024.0 * 1024.0;

impl ResourceMonitor {
    /// Starts sampling every `interval` (at least
    /// [`sysinfo::MINIMUM_CPU_UPDATE_INTERVAL`], for a CPU reading that means
    /// something).
    ///
    /// Returns once the memory at start is read, so what follows the call
    /// (loading a model) is counted.
    ///
    /// # Errors
    ///
    /// When the process id is unknown or the thread cannot start.
    pub fn start(interval: Duration) -> Result<Self, ResourceError> {
        let pid = sysinfo::get_current_pid()?;
        let system = System::new()?;
        let interval = interval.max(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        let (stop, stopped) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("bench-resources".into())
            .spawn(move || sample(system, pid, &stopped, interval, &ready_tx))
            .map_err(ResourceError::Spawn)?;
        // A thread that ends before it is ready makes `recv` fail; `stop`
        // then reports its panic.
        if ready_rx.recv().is_err() {
            tracing::debug!("the sampling thread ended before its first reading");
        }
        Ok(Self { stop, handle })
    }

    /// Stops sampling and returns the statistics.
    ///
    /// # Errors
    ///
    /// [`ResourceError::Panicked`] if the sampling thread panicked.
    pub fn stop(self) -> Result<ResourceStats, ResourceError> {
        // A thread already gone has dropped its receiver: `join` tells why.
        if self.stop.send(()).is_err() {
            tracing::debug!("the sampling thread had ended");
        }
        self.handle.join().map_err(|_panic| ResourceError::Panicked)
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "memory in bytes and sample counts stay far below 2^52"
)]
fn sample(
    mut system: System,
    pid: Pid,
    stop: &Receiver<()>,
    interval: Duration,
    ready: &Sender<()>,
) -> ResourceStats {
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
    let refresh = |system: &mut System| {
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
        system.refresh_cpu_usage();
        system.process(pid).map(|process| {
            (
                f64::from(process.cpu_usage()),
                process.memory() as f64 / MIB,
                f64::from(system.global_cpu_usage()),
            )
        })
    };

    let mut stats = ResourceStats::default();
    // The first reading only starts the CPU counters.
    if let Some((_, rss, _)) = refresh(&mut system) {
        stats.rss_start_mib = rss;
        stats.rss_peak_mib = rss;
    }
    if ready.send(()).is_err() {
        // `start` is gone: nobody reads the result.
        return stats;
    }
    let (mut cpu_sum, mut machine_sum) = (0.0, 0.0);
    let mut last = Instant::now();
    loop {
        // One wake-up per sample, or at once on `stop` (or its drop).
        let stopping = !matches!(
            stop.recv_timeout(interval.saturating_sub(last.elapsed())),
            Err(RecvTimeoutError::Timeout)
        );
        // One last sample at the stop if it covers enough time, and always
        // one sample, even after an early stop.
        if stopping && stats.samples > 0 && last.elapsed() < sysinfo::MINIMUM_CPU_UPDATE_INTERVAL {
            break;
        }
        last = Instant::now();
        if let Some((cpu, rss, machine)) = refresh(&mut system) {
            stats.samples += 1;
            cpu_sum += cpu;
            machine_sum += machine;
            stats.cpu_peak_percent = stats.cpu_peak_percent.max(cpu);
            stats.rss_peak_mib = stats.rss_peak_mib.max(rss);
        }
        if stopping {
            break;
        }
    }
    if stats.samples > 0 {
        stats.cpu_mean_percent = cpu_sum / stats.samples as f64;
        stats.machine_cpu_mean_percent = machine_sum / stats.samples as f64;
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, ResourceMonitor};

    #[test]
    fn an_immediate_stop_still_gives_one_sample() {
        let stats = ResourceMonitor::start(Duration::from_millis(200))
            .unwrap()
            .stop()
            .unwrap();
        assert_eq!(stats.samples, 1, "{stats:?}");
        assert!(stats.rss_start_mib > 0.0 && stats.rss_peak_mib >= stats.rss_start_mib);
    }

    #[test]
    fn counts_a_busy_thread_and_an_allocation() {
        let monitor = ResourceMonitor::start(Duration::from_millis(200)).unwrap();
        let started = Instant::now();
        let mut buffer: Vec<u8> = Vec::new();
        let mut x = 0_u64;
        while started.elapsed() < Duration::from_millis(1200) {
            if buffer.is_empty() && started.elapsed() > Duration::from_millis(300) {
                // 64 MiB written after the first reading, to be resident.
                buffer = vec![1_u8; 64 << 20];
            }
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        }
        std::hint::black_box((x, &buffer));
        let stats = monitor.stop().unwrap();
        drop(buffer);
        // No absolute CPU threshold: on a loaded machine the busy thread
        // may not get a core.
        assert!(stats.samples >= 1, "{stats:?}");
        assert!(stats.cpu_peak_percent > 0.0, "{stats:?}");
        assert!(stats.cpu_mean_percent <= stats.cpu_peak_percent);
        assert!(stats.machine_cpu_mean_percent > 0.0, "{stats:?}");
        assert!(
            stats.rss_peak_mib >= stats.rss_start_mib + 32.0,
            "{stats:?}"
        );
    }
}
