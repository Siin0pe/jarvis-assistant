//! The telemetry of a visible HUD, wired on the system's
//! graphics card and processor: NVML on Windows and Linux, the kernel's
//! counters on Linux for AMD, nothing on macOS yet. Both probes are the
//! ones the journey's machine step reads.

use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator, Telemetry};
use jarvis_protocol::{CpuProbe, GpuProbe, VoiceLink};
use jarvis_voice::VoiceServiceClient;

use crate::network::SystemNetwork;

/// The telemetry of `orchestrator`'s turns, with the voice's levels and
/// `gpu`'s and `cpu`'s measures, and the system's network.
pub(super) fn of(
    bus: &EventBus,
    orchestrator: &Arc<Orchestrator>,
    voice: &Arc<VoiceServiceClient>,
    gpu: &Arc<dyn GpuProbe>,
    cpu: &Arc<dyn CpuProbe>,
) -> Telemetry {
    Telemetry::new(
        bus.clone(),
        Arc::clone(orchestrator),
        Arc::clone(voice) as Arc<dyn VoiceLink>,
        Arc::clone(gpu),
        Arc::clone(cpu),
        Arc::new(SystemNetwork),
    )
}
