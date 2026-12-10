//! The telemetry of a visible HUD (JAR-140, JAR-166), wired on the system's
//! graphics card and processor: NVML on Windows and Linux, the kernel's
//! counters on Linux for AMD, nothing on macOS yet. The card's probe is the
//! same one the journey's machine step reads (JAR-262).

use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator, Telemetry};
use jarvis_protocol::{GpuProbe, VoiceLink};
use jarvis_voice::VoiceServiceClient;

use crate::cpu::SystemCpu;

/// The telemetry of `orchestrator`'s turns, with the voice's levels and
/// `gpu`'s and the processor's measures.
pub(super) fn of(
    bus: &EventBus,
    orchestrator: &Arc<Orchestrator>,
    voice: &Arc<VoiceServiceClient>,
    gpu: Arc<dyn GpuProbe>,
) -> Telemetry {
    Telemetry::new(
        bus.clone(),
        Arc::clone(orchestrator),
        Arc::clone(voice) as Arc<dyn VoiceLink>,
        gpu,
        Arc::new(SystemCpu::default()),
    )
}
