//! The graphics card's measures for the HUD's telemetry (`telemetry.tick`,
//! spec §6.7): what the core asks of the system, through [`GpuProbe`].
//! These types stay inside the core process: the HUD reads them in the
//! tick's own fields.
//!
//! The card itself, its memory and its driver are read once, for the
//! first-launch journey's « The machine » step: [`GraphicsCard`]. The user
//! chooses what the language model runs on with [`GraphicsChoice`]
//! (ADR-0125).

use async_trait::async_trait;
use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The library llama-server computes with on a graphics card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GpuBackend {
    /// NVIDIA's CUDA: an NVIDIA card with a recent driver.
    Cuda,
    /// Vulkan, which comes with the card's driver: AMD, Intel, and an NVIDIA
    /// card CUDA cannot use.
    Vulkan,
}

/// What the language model runs on (« Carte graphique » in the settings).
///
/// [`Cuda`](Self::Cuda) and [`Vulkan`](Self::Vulkan) are preferences: a
/// machine that has no such card is served as by
/// [`Automatic`](Self::Automatic), so a card removed never leaves Jarvis
/// without its model.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName,
)]
#[serde(rename_all = "camelCase")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum GraphicsChoice {
    /// The dedicated card with the most memory, CUDA first for equal ones;
    /// the processor when the machine has no dedicated card.
    #[default]
    Automatic,
    /// A card CUDA computes on.
    Cuda,
    /// A card Vulkan computes on, a graphics chip that shares the machine's
    /// memory included when there is no other.
    Vulkan,
    /// No card: the processor alone.
    Processor,
}

/// The graphics card the language model can run on, as llama-server and the
/// card's driver report it.
///
/// Each value they did not give is `None`, never a made-up zero. The name and
/// version are shown to the user; the memory is what the tier is proposed
/// from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct GraphicsCard {
    /// The card's name, as its driver reports it, for example
    /// `NVIDIA GeForce RTX 5080` or `AMD Radeon RX 6800 XT`.
    pub name: Option<String>,
    /// What computes on it.
    pub backend: GpuBackend,
    /// Total video memory, in MiB.
    pub vram_total_mib: Option<crate::Mib>,
    /// Free video memory, in MiB.
    pub vram_free_mib: Option<crate::Mib>,
    /// The NVIDIA driver's version, as it reports it, for example
    /// `580.65.06`; `None` for another vendor's card.
    pub driver_version: Option<String>,
}

/// One reading of the graphics card. A value the system did not give is
/// `None`, never zero: a machine without a graphics card, or a system whose
/// reading is not built, shows nothing rather than an empty card.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GpuSample {
    /// Video memory used, in MiB.
    pub vram_used_mib: Option<crate::Mib>,
    /// Video memory of the card, in MiB.
    pub vram_total_mib: Option<crate::Mib>,
    /// Load of the card, 0 to 100.
    pub gpu_percent: Option<f32>,
    /// The name of the card read, as its driver reports it.
    pub name: Option<String>,
}

/// Reads the graphics card, once a second while the HUD is visible.
/// Implemented per system, through each system's API, by an adapter crate
/// the shell wires.
#[async_trait]
pub trait GpuProbe: Send + Sync {
    /// The card's state now. Runs off the async threads when the system's
    /// call blocks.
    async fn sample(&self) -> GpuSample;

    /// The card [`GraphicsChoice::Automatic`] runs the model on, its memory
    /// and its driver, read once by the journey; `None` on a machine without
    /// a dedicated one. Runs off the async threads when the system's call
    /// blocks.
    async fn card(&self) -> Option<GraphicsCard>;
}
