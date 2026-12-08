//! The processor's load for the HUD's telemetry (`telemetry.tick`, spec
//! §6.7): what the core asks of the system, through [`CpuProbe`].

use async_trait::async_trait;

/// Reads the load of the whole machine, once a second while the HUD is
/// visible. Implemented by an adapter the shell wires.
#[async_trait]
pub trait CpuProbe: Send + Sync {
    /// The load since the previous call, 0 to 100; `None` when the system
    /// gives none.
    ///
    /// A load is a difference of two readings: the first value after a
    /// pause covers the whole pause, so the core drops the first value of
    /// each feed. Runs off the async threads when the system's call blocks.
    async fn sample(&self) -> Option<f32>;
}
