//! A model profile switch, as the core publishes it: the server
//! stops and starts again on the new profile (`model.health` `starting`,
//! then `ready`), then `profile.changed`; telemetry ticks every second.

use crate::event::{Event, EventEnvelope};
use crate::ids::ModelProfileId;
use crate::model::ModelHealth;

use super::script::Script;

/// The graphics memory of the standard profile, then of the light one, in
/// MiB, on a 24 GiB card.
const STANDARD_VRAM_MIB: u32 = 14_540;
const LIGHT_VRAM_MIB: u32 = 6_250;
const VRAM_TOTAL_MIB: u32 = 24_576;

/// The standard profile at rest, then a switch to the light one, asked by
/// the user 1 s in: `ProfileManager::select` restarts the server
/// (`model.health`), then publishes `profile.changed` once it runs.
#[must_use]
pub fn profile_switch() -> Vec<EventEnvelope> {
    let tick = |vram: Option<u32>| Event::TelemetryTick {
        vram_used_mib: vram.map(crate::Mib::new),
        vram_total_mib: Some(crate::Mib::new(VRAM_TOTAL_MIB)),
        gpu_percent: Some(1.0),
        gpu_name: None,
        cpu_percent: None,
        online: Some(true),
        tokens_per_second: None,
        last_first_token_ms: None,
        last_first_word_ms: None,
        context_used_tokens: 0,
        context_max_tokens: 32_768,
    };
    Script::new(None)
        .after(
            0,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            0,
            Event::ProfileChanged {
                profile: ModelProfileId::new("standard"),
            },
        )
        .after(0, tick(Some(STANDARD_VRAM_MIB)))
        .after(
            1_000,
            Event::ModelHealth {
                health: ModelHealth::Starting,
            },
        )
        // The old model is unloaded, the new one loads.
        .after(0, tick(Some(STANDARD_VRAM_MIB)))
        .after(1_000, tick(Some(1_180)))
        .after(1_000, tick(Some(4_020)))
        .after(
            700,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            5,
            Event::ProfileChanged {
                profile: ModelProfileId::new("light"),
            },
        )
        .after(295, tick(Some(LIGHT_VRAM_MIB)))
        .after(1_000, tick(Some(LIGHT_VRAM_MIB)))
        .done()
}
