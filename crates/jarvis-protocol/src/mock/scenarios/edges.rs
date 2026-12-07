//! The full screen's edges (JAR-145): the model's state in the header, the
//! function in use among the chips, and the telemetry in the footer.

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::{PluginId, ToolCallId};
use crate::model::ModelHealth;
use crate::permission::Decision;
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState, VoiceHealth};

use super::script::{Script, text};

/// The profile's context, as `telemetry.tick` gives it.
const CONTEXT_MAX: u32 = 32_768;

/// A tick of `telemetry.tick`: graphics memory in MiB, speed, context used.
fn tick(vram_used_mib: Option<u32>, tokens_per_second: Option<f32>, context: u32) -> Event {
    Event::TelemetryTick {
        vram_used_mib,
        vram_total_mib: Some(24_576),
        gpu_percent: None,
        tokens_per_second,
        last_first_word_ms: None,
        context_used_tokens: context,
        context_max_tokens: CONTEXT_MAX,
    }
}

/// The voice ready and listening for « Jarvis »; the model as `health`.
fn with_model(health: ModelHealth) -> Script {
    Script::new(None)
        .after(0, Event::ModelHealth { health })
        .after(
            0,
            Event::VoiceHealth {
                health: VoiceHealth::Ready,
            },
        )
        .after(
            0,
            Event::ListenState {
                state: ListenState::Idle,
            },
        )
}

/// The model loads: `starting` for 6 s, ticks with no speed yet and the
/// graphics memory filling, then `ready`.
#[must_use]
pub fn model_starting() -> Vec<EventEnvelope> {
    let mut script = with_model(ModelHealth::Starting).after(0, tick(None, None, 0));
    for second in 1..6_u32 {
        script = script.after(1_000, tick(Some(2_400 * second), None, 0));
    }
    script
        .after(
            400,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(600, tick(Some(14_541), None, 0))
        .done()
}

/// The model server gave up after three restarts (ADR-0013): `down`, and
/// no telemetry from it.
#[must_use]
pub fn model_down() -> Vec<EventEnvelope> {
    with_model(ModelHealth::Ready)
        .after(0, tick(Some(14_541), Some(38.0), 19_000))
        .after(
            1_000,
            Event::ModelHealth {
                health: ModelHealth::Down {
                    reason: "llama-server exited 3 times in 10 minutes".into(),
                },
            },
        )
        .after(1_000, tick(None, None, 19_000))
        .done()
}

/// The mockup's instant: the web search runs for a spoken request while
/// the telemetry reads 14.2 / 24 GB, 38 tokens/s and 19,000 tokens of
/// context. The `jarvis.web` chip is the active one while its call runs.
#[must_use]
pub fn web_search() -> Vec<EventEnvelope> {
    let call = |decision| ToolCall {
        id: ToolCallId::new("call-20"),
        plugin_id: PluginId::new("jarvis.web"),
        tool: "web.search".into(),
        arguments: json!({ "query": "résultats du dernier build" }),
        decision,
        summary: Some("Chercher « résultats du dernier build »".into()),
    };
    with_model(ModelHealth::Ready)
        .after(0, tick(Some(14_541), Some(38.0), 18_200))
        .after(
            200,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .turn("turn-20")
        .after(
            300,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Cherche les derniers résultats du build et résume-moi les erreurs."
                        .into(),
                    lang: Lang::Fr,
                },
            },
        )
        .after(
            500,
            Event::ToolCall {
                call: call(Some(Decision::Allow)),
            },
        )
        .after(0, tick(Some(14_541), Some(38.0), 19_000))
        .after(1_000, tick(Some(14_541), Some(38.0), 19_000))
        .after(
            500,
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("call-20"),
                    content: text("3 pages lues."),
                    is_error: false,
                    undo: None,
                },
            },
        )
        .after(
            300,
            Event::TurnDelta {
                text: "Deux tests d'intégration échouent.".into(),
            },
        )
        .after(200, tick(Some(14_541), Some(38.0), 19_400))
        .after(
            800,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(1_600),
                    first_word_ms: None,
                    total_ms: 2_600,
                },
                error: None,
            },
        )
        .after(0, tick(Some(14_541), Some(38.0), 19_400))
        .done()
}
