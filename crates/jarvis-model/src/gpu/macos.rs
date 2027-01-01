//! macOS' graphics card counters: not built yet. Metal's
//! `MTLDevice.recommendedMaxWorkingSetSize` and `currentAllocatedSize`
//! could report them; until then every value stays `None` and the HUD shows
//! none. This is a follow-up, noted in `docs/architecture.md`.

use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_protocol::GpuSample;

use crate::manager::RunningServer;

/// No value, and one debug line saying why.
#[derive(Debug, Default)]
pub(super) struct Counters {
    said: AtomicBool,
}

impl Counters {
    /// No reading, whatever the server computes on.
    pub(super) fn sample(&self, _running: Option<RunningServer>) -> GpuSample {
        if !self.said.swap(true, Ordering::Relaxed) {
            tracing::debug!("graphics card telemetry off on macOS: its reading is a follow-up");
        }
        GpuSample::default()
    }
}
