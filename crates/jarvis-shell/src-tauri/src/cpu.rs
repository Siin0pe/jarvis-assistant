//! The processor's load for the HUD's telemetry
//! ([`CpuProbe`](jarvis_protocol::CpuProbe), JAR-195), read with `sysinfo`
//! on every system. The shell plugs [`SystemCpu`] into the core's
//! `Telemetry`.
//!
//! One `System` lives as long as Jarvis: `sysinfo` computes the load between
//! two refreshes of the same instance, and the telemetry's second is past its
//! `MINIMUM_CPU_UPDATE_INTERVAL` (200 ms). The reading runs on the blocking
//! pool.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::CpuProbe;
use parking_lot::Mutex;
use sysinfo::System;

/// The whole machine's load.
#[derive(Debug, Default)]
pub(crate) struct SystemCpu {
    system: Arc<Mutex<System>>,
}

#[async_trait]
impl CpuProbe for SystemCpu {
    async fn sample(&self) -> Option<f32> {
        let system = Arc::clone(&self.system);
        let read = tokio::task::spawn_blocking(move || {
            let mut system = system.lock();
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
