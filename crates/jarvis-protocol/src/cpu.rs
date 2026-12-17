//! The processor's load for the HUD's telemetry (`telemetry.tick`, spec
//! §6.7), and the processor and memory the journey's « The machine » step
//! shows: what the core asks of the system, through [`CpuProbe`].
//! [`Hardware`] stays inside the core process: the HUD reads it in
//! [`MachineState`](crate::MachineState).

use async_trait::async_trait;

use crate::onboarding::Processor;

/// The processor and the memory of the machine, read once. A value the
/// system did not give is `None`, never zero.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hardware {
    /// The processor, `None` when the system lists none.
    pub processor: Option<Processor>,
    /// The machine's memory, in MiB.
    pub memory_total_mib: Option<crate::Mib>,
}

/// Reads the load of the whole machine, once a second while the HUD is
/// visible, and the processor and memory once for the journey. Implemented
/// by an adapter the shell wires.
#[async_trait]
pub trait CpuProbe: Send + Sync {
    /// The load since the previous call, 0 to 100; `None` when the system
    /// gives none.
    ///
    /// A load is a difference of two readings: the first value after a
    /// pause covers the whole pause, so the core drops the first value of
    /// each feed. Runs off the async threads when the system's call blocks.
    async fn sample(&self) -> Option<f32>;

    /// The processor, its cores and threads, and the machine's memory, read
    /// once by the journey. Runs off the async threads when the system's
    /// call blocks.
    async fn hardware(&self) -> Hardware;
}
