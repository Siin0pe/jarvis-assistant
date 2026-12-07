//! The graphics card's reading for the HUD's telemetry ([`GpuProbe`],
//! JAR-140). No system reading is built yet (JAR-166): [`UnreadGpu`] stands
//! in, and says so.

use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use jarvis_protocol::{GpuProbe, GpuSample};

/// A [`GpuProbe`] for a system whose reading is not built yet: every value
/// is unknown, and the HUD shows none. It says so once, at the first
/// reading.
#[derive(Debug, Default)]
pub(crate) struct UnreadGpu {
    said: AtomicBool,
}

#[async_trait]
impl GpuProbe for UnreadGpu {
    async fn sample(&self) -> GpuSample {
        if !self.said.swap(true, Ordering::Relaxed) {
            tracing::info!("graphics card telemetry off: no system reading built yet");
        }
        GpuSample::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_unread_gpu_knows_no_value() {
        let gpu = UnreadGpu::default();
        assert_eq!(gpu.sample().await, GpuSample::default());
        assert_eq!(gpu.sample().await.vram_total_mib, None);
    }
}
