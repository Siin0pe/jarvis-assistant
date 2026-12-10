//! The graphics card's measures for the HUD's telemetry (`telemetry.tick`,
//! spec §6.7): what the core asks of the system, through [`GpuProbe`].
//! These types stay inside the core process: the HUD reads them in the
//! tick's own fields.
//!
//! The card itself, its memory and its driver are read once, for the
//! first-launch journey's « The machine » step (JAR-262): [`NvidiaCard`].

use async_trait::async_trait;

use crate::onboarding::NvidiaCard;

/// One reading of the graphics card. A value the system did not give is
/// `None`, never zero: a machine without a graphics card, or a system whose
/// reading is not built, shows nothing rather than an empty card.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GpuSample {
    /// Video memory used, in MiB.
    pub vram_used_mib: Option<u32>,
    /// Video memory of the card, in MiB.
    pub vram_total_mib: Option<u32>,
    /// Load of the card, 0 to 100.
    pub gpu_percent: Option<f32>,
}

/// Reads the graphics card, once a second while the HUD is visible.
/// Implemented per system, through each system's API, by an adapter crate
/// the shell wires (JAR-166).
#[async_trait]
pub trait GpuProbe: Send + Sync {
    /// The card's state now. Runs off the async threads when the system's
    /// call blocks.
    async fn sample(&self) -> GpuSample;

    /// The NVIDIA card, its memory and its driver, read once by the journey
    /// (JAR-262); `None` on a machine without one. Runs off the async
    /// threads when the system's call blocks.
    async fn card(&self) -> Option<NvidiaCard>;
}
