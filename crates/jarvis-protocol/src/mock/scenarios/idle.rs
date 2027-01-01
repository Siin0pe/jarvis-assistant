//! Scripted events while no turn runs: telemetry and states, a reminder.

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::NoticeId;
use crate::ids::{ModelProfileId, PlanId, PluginId, ToolCallId};
use crate::notice::{Notice, NoticeAction, NoticeLevel};
use crate::permission::{AlwaysOffer, Decision, PlannedCall, ToolPlan};
use crate::plugin::{ToolAsk, ToolEffect};
use crate::tool::{ToolCall, ToolOutcome, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState};

use super::script::{Script, text};

/// Pause, automatic pause, plugin crash, profile switch, telemetry: the
/// events outside a turn.
#[must_use]
pub fn idle_events() -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            0,
            Event::ListenState {
                state: ListenState::Paused,
            },
        )
        .after(
            1_000,
            Event::TelemetryTick {
                vram_used_mib: Some(crate::Mib::new(15_200)),
                vram_total_mib: Some(crate::Mib::new(24_576)),
                gpu_percent: Some(1.5),
                gpu_name: None,
                cpu_percent: Some(2.0),
                online: Some(true),
                tokens_per_second: Some(32.0),
                last_first_token_ms: Some(crate::Millis::new(420)),
                last_first_word_ms: Some(crate::Millis::new(780)),
                context_used_tokens: 6_144,
                context_max_tokens: 32_768,
            },
        )
        .after(
            2_000,
            Event::PluginState {
                plugin_id: PluginId::new("jarvis.mail"),
                state: crate::plugin::PluginState::Restarting { attempt: 1 },
            },
        )
        .after(
            500,
            Event::PluginState {
                plugin_id: PluginId::new("jarvis.mail"),
                state: crate::plugin::PluginState::Running,
            },
        )
        .after(
            1_000,
            Event::ProfileChanged {
                profile: ModelProfileId::new("light"),
            },
        )
        .after(1_000, Event::VoiceOutput { enabled: false })
        .after(
            60_000,
            Event::ListenState {
                state: ListenState::Idle,
            },
        )
        .done()
}

/// A reminder of the `jarvis.reminders` plugin rings while Jarvis is idle:
/// a notice with buttons, said aloud; Jarvis keeps listening, and "dans dix
/// minutes" snoozes it without the wake word, then the plugin closes the
/// notice.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one long scenario reads better in one piece"
)]
pub fn reminder_notice() -> Vec<EventEnvelope> {
    let plugin = || PluginId::new("jarvis.reminders");
    let snooze = ToolCall {
        id: ToolCallId::new("call-3"),
        plugin_id: plugin(),
        tool: "reminders.snooze".into(),
        arguments: json!({ "id": "rem-1", "minutes": 10 }),
        decision: Some(Decision::Allow),
        summary: Some("Reporter « appeler Paul » de 10 minutes".into()),
        label: None,
    };
    let plan = ToolPlan {
        id: PlanId::new("plan-3"),
        calls: vec![PlannedCall {
            call: ToolCall {
                decision: None,
                ..snooze.clone()
            },
            summary: "reporter « appeler Paul » de 10 minutes".into(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Never,
            },
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: "Je reporte le rappel de dix minutes.".into(),
        untrusted_sources: Vec::new(),
    };
    let ended = |total_ms: u64| Event::TurnEnded {
        status: TurnStatus::Done,
        latency: LatencyStats {
            first_token_ms: None,
            first_word_ms: Some(crate::Millis::new(180)),
            total_ms: crate::Millis::new(total_ms),
        },
        error: None,
    };
    let action = |label: &str, tool: &str, arguments| NoticeAction {
        label: label.into(),
        tool: tool.into(),
        arguments,
    };
    Script::new(None)
        .after(
            0,
            Event::Notice {
                notice: Notice {
                    id: NoticeId::new("notice-1"),
                    plugin_id: Some(plugin()),
                    level: NoticeLevel::Info,
                    text: "Rappel : appeler Paul.".into(),
                    spoken: true,
                    actions: vec![
                        action("C'est fait", "reminders.done", json!({ "id": "rem-1" })),
                        action(
                            "Plus tard",
                            "reminders.snooze",
                            json!({ "id": "rem-1", "minutes": 10 }),
                        ),
                    ],
                },
            },
        )
        .turn("turn-6")
        .after(
            5,
            Event::TurnStarted {
                input: UserInput::Notice {
                    plugin_id: Some(plugin()),
                    text: "Rappel : appeler Paul.".into(),
                },
                lang: Lang::Fr,
            },
        )
        .after(
            1,
            Event::TurnDelta {
                text: "Rappel : appeler Paul.".into(),
            },
        )
        .after(170, Event::SpeechState { speaking: true })
        .after(1_500, Event::SpeechState { speaking: false })
        .after(1, ended(1_680))
        .after(
            1,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .turn("turn-7")
        .after(
            2_300,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Dans dix minutes".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(700, Event::ToolPlan { plan })
        .after(5, Event::ToolCall { call: snooze })
        .after(
            20,
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("call-3"),
                    content: text("Rappel reporté à 15 h 10."),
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
            1,
            Event::NoticeClosed {
                id: NoticeId::new("notice-1"),
            },
        )
        .after(
            400,
            Event::TurnDelta {
                text: "C'est noté, je te le redis à 15 h 10.".into(),
            },
        )
        .after(10, ended(2_900))
        .done()
}
