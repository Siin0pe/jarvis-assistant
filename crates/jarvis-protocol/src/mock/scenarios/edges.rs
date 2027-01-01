//! The full screen's edges: the model's state in the header, a tool call
//! running, and the telemetry in the footer, with the minute of readings its
//! curves draw.

use serde_json::json;

use crate::command::CommandOutcome;
use crate::event::{Event, EventEnvelope};
use crate::ids::{PluginId, ToolCallId};
use crate::mock::outcomes::onboarding;
use crate::model::ModelHealth;
use crate::permission::Decision;
use crate::tool::{ToolCall, ToolOutcome, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState, VoiceHealth};

use super::script::{Script, text};

/// The profile's context, as `telemetry.tick` gives it.
const CONTEXT_MAX: u32 = 32_768;

/// A tick of `telemetry.tick`: graphics memory in MiB, speed, context used.
fn tick(vram_used_mib: Option<u32>, tokens_per_second: Option<f32>, context: u32) -> Event {
    Event::TelemetryTick {
        vram_used_mib: vram_used_mib.map(crate::Mib::new),
        vram_total_mib: Some(crate::Mib::new(24_576)),
        gpu_percent: None,
        gpu_name: None,
        cpu_percent: None,
        online: Some(true),
        tokens_per_second,
        last_first_token_ms: None,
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

/// The model server gave up after three restarts (ADR-0242): `down`, and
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
/// context. The web search has no window, so no icon in the bar of functions.
#[must_use]
pub fn web_search() -> Vec<EventEnvelope> {
    let call = |decision| ToolCall {
        id: ToolCallId::new("call-20"),
        plugin_id: PluginId::new("jarvis.web"),
        tool: "web.search".into(),
        arguments: json!({ "query": "résultats du dernier build" }),
        decision,
        summary: Some("Chercher « résultats du dernier build »".into()),
        label: None,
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
                lang: Lang::Fr,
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
                    outcome: ToolOutcome::Done,
                    undo: None,
                    receipt: None,
                    recorded: None,
                    names: None,
                },
                duration_ms: None,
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
                    first_token_ms: Some(crate::Millis::new(1_600)),
                    first_word_ms: None,
                    total_ms: crate::Millis::new(2_600),
                },
                error: None,
            },
        )
        .after(0, tick(Some(14_541), Some(38.0), 19_400))
        .done()
}

/// One reading of the indicators on a busy card: the loads, the speed and
/// the context.
fn reading(cpu: f32, gpu: f32, speed: f32, first_token_ms: u64, context: u32) -> Event {
    Event::TelemetryTick {
        vram_used_mib: Some(crate::Mib::new(if gpu > 10.0 { 17_400 } else { 14_541 })),
        vram_total_mib: Some(crate::Mib::new(24_576)),
        gpu_percent: Some(gpu),
        gpu_name: Some("NVIDIA GeForce RTX 4090".to_owned()),
        cpu_percent: Some(cpu),
        online: Some(true),
        tokens_per_second: Some(speed),
        last_first_word_ms: None,
        last_first_token_ms: Some(crate::Millis::new(first_token_ms)),
        context_used_tokens: context,
        context_max_tokens: CONTEXT_MAX,
    }
}

/// The indicators over time: a tick each second, 55 s at rest,
/// then a written answer during which the loads rise and the speed moves
/// live, then at rest again with the answer's speed.
#[must_use]
pub fn indicators() -> Vec<EventEnvelope> {
    let mut script = with_model(ModelHealth::Ready);
    if let CommandOutcome::Onboarding { mut onboarding } = onboarding() {
        // The journey is over: the footer names the processor it read.
        onboarding.open = false;
        script = script.after(0, Event::OnboardingState { state: onboarding });
    }
    for second in 0..55_u8 {
        let wobble = f32::from(second % 5);
        script = script.after(
            if second == 0 { 0 } else { 1_000 },
            reading(4.0 + wobble, 1.0 + wobble / 2.0, 36.0, 480, 18_200),
        );
    }
    script = script.turn("turn-21").after(
        500,
        Event::TurnStarted {
            input: UserInput::Text {
                attachments: None,
                text: "Résume les erreurs du dernier build.".into(),
            },
            lang: Lang::Fr,
        },
    );
    // Each second of the answer: CPU, GPU, tokens/s, and the words written.
    let answer = [
        (48.0, 72.0, 31.0, "Deux tests d'intégration "),
        (61.0, 93.0, 36.5, "échouent, tous deux "),
        (55.0, 95.0, 39.0, "sur le délai de connexion "),
        (52.0, 91.0, 40.5, "à la base. "),
        (57.0, 94.0, 38.0, "Je relance avec "),
        (50.0, 92.0, 38.5, "20 secondes de délai."),
    ];
    for ((cpu, gpu, speed, words), second) in answer.into_iter().zip(0_u32..) {
        script = script
            .after(500, reading(cpu, gpu, speed, 410, 18_300 + 120 * second))
            .after(500, Event::TurnDelta { text: words.into() });
    }
    script = script.after(
        300,
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats {
                first_token_ms: Some(crate::Millis::new(410)),
                first_word_ms: None,
                total_ms: crate::Millis::new(6_300),
            },
            error: None,
        },
    );
    for (cpu, gpu) in [(14.0, 22.0), (6.0, 3.0), (4.0, 1.0)] {
        script = script.after(1_000, reading(cpu, gpu, 38.5, 410, 19_000));
    }
    script.done()
}
