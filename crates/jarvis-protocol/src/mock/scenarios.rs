//! Scripted event streams, as the core would publish them, for the HUD and
//! the CLI to work without the core. `cargo test` writes them as JSON
//! fixtures next to the TypeScript bindings.

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::NoticeId;
use crate::ids::{ModelProfileId, PlanId, PluginId, ToolCallId, TurnId};
use crate::model::ModelHealth;
use crate::notice::{Notice, NoticeAction, NoticeLevel};
use crate::permission::{
    Decision, PermissionReason, PermissionRequest, PlannedCall, ToolPlan, UserDecision,
};
use crate::tool::{ToolCall, ToolContent, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState};

/// Builds envelopes with increasing `seq` and `tsMs`.
struct Script {
    seq: u64,
    ts_ms: u64,
    turn: Option<TurnId>,
    events: Vec<EventEnvelope>,
}

impl Script {
    fn new(turn: Option<&str>) -> Self {
        Self {
            seq: 0,
            ts_ms: 10_000,
            turn: turn.map(TurnId::new),
            events: Vec::new(),
        }
    }

    fn after(mut self, ms: u64, event: Event) -> Self {
        self.seq += 1;
        self.ts_ms += ms;
        self.events.push(EventEnvelope {
            seq: self.seq,
            ts_ms: self.ts_ms,
            turn_id: self.turn.clone(),
            event,
        });
        self
    }

    /// Following events belong to another turn.
    fn turn(mut self, turn: &str) -> Self {
        self.turn = Some(TurnId::new(turn));
        self
    }

    fn done(self) -> Vec<EventEnvelope> {
        self.events
    }
}

fn delete_call(decision: Option<Decision>) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("call-1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.delete".into(),
        arguments: json!({ "path": "C:\\Users\\me\\Documents\\brouillon.docx" }),
        decision,
        summary: Some("Supprimer Documents\\brouillon.docx".into()),
    }
}

/// A spoken question, a streamed answer read aloud.
#[must_use]
pub fn full_turn() -> Vec<EventEnvelope> {
    Script::new(Some("turn-1"))
        .after(
            0,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .after(
            1_800,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Quelle heure est-il ?".into(),
                    lang: Lang::Fr,
                },
            },
        )
        .after(
            400,
            Event::TurnDelta {
                text: "Il est ".into(),
            },
        )
        .after(
            80,
            Event::TurnDelta {
                text: "15 h 42.".into(),
            },
        )
        .after(300, Event::SpeechState { speaking: true })
        .after(1_200, Event::SpeechState { speaking: false })
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(400),
                    first_word_ms: Some(780),
                    total_ms: 1_990,
                },
                error: None,
            },
        )
        .done()
}

fn text(text: &str) -> Vec<ToolContent> {
    vec![ToolContent::Text { text: text.into() }]
}

/// A deletion announced ("Je vais…"), validated aloud ("Je continue ?",
/// "oui"), then run.
#[must_use]
pub fn permission_ask() -> Vec<EventEnvelope> {
    let plan = ToolPlan {
        id: PlanId::new("plan-1"),
        calls: vec![PlannedCall {
            call: delete_call(None),
            summary: "supprimer Documents\\brouillon.docx".into(),
            read_only: false,
            reason: Some(PermissionReason::DeleteFile),
            needs_validation: true,
        }],
        announcement: "Je vais supprimer Documents\\brouillon.docx.".into(),
    };
    let request = PermissionRequest { plan: plan.clone() };
    Script::new(Some("turn-2"))
        .after(
            0,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Supprime mon brouillon".into(),
                    lang: Lang::Fr,
                },
            },
        )
        .after(600, Event::ToolPlan { plan })
        .after(5, Event::PermissionRequest { request })
        .after(150, Event::SpeechState { speaking: true })
        .after(1_600, Event::SpeechState { speaking: false })
        .after(
            1_400,
            Event::PermissionDecision {
                plan_id: PlanId::new("plan-1"),
                decision: UserDecision::AllowOnce,
                rejected: vec![],
            },
        )
        .after(
            5,
            Event::ToolCall {
                call: delete_call(Some(Decision::Allow)),
            },
        )
        .after(
            40,
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("call-1"),
                    content: text("Supprimé, récupérable dans la corbeille."),
                    is_error: false,
                    undo: Some(crate::tool::Undo {
                        tool: "files.restore".into(),
                        arguments: json!({ "path": "C:\\Users\\me\\Documents\\brouillon.docx" }),
                        label: "Restaurer brouillon.docx".into(),
                    }),
                },
            },
        )
        .after(
            500,
            Event::TurnDelta {
                text: "C'est fait.".into(),
            },
        )
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(600),
                    first_word_ms: Some(760),
                    total_ms: 4_310,
                },
                error: None,
            },
        )
        .done()
}

/// A long read-only tool reports progress; the user types a new request,
/// which interrupts the turn and starts the next one in the same session.
#[must_use]
pub fn interrupted_turn() -> Vec<EventEnvelope> {
    let read = ToolCall {
        id: ToolCallId::new("call-2"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "pdf.read".into(),
        arguments: json!({ "path": "C:\\Users\\me\\Documents\\rapport.pdf" }),
        decision: Some(Decision::Allow),
        summary: Some("Lire rapport.pdf".into()),
    };
    let progress = |page: u32| Event::ToolProgress {
        call_id: ToolCallId::new("call-2"),
        message: Some(format!("Lecture de la page {page} sur 40")),
        progress: Some(f64::from(page)),
        total: Some(40.0),
    };
    Script::new(Some("turn-4"))
        .after(
            0,
            Event::TurnStarted {
                input: UserInput::Text {
                    text: "Résume rapport.pdf".into(),
                },
            },
        )
        .after(500, Event::ToolCall { call: read })
        .after(1_000, progress(6))
        .after(1_000, progress(12))
        .after(
            700,
            Event::TurnEnded {
                status: TurnStatus::Interrupted,
                latency: LatencyStats {
                    first_token_ms: Some(500),
                    first_word_ms: None,
                    total_ms: 3_250,
                },
                error: None,
            },
        )
        .turn("turn-5")
        .after(
            1,
            Event::TurnStarted {
                input: UserInput::Text {
                    text: "Non, juste la conclusion".into(),
                },
            },
        )
        .after(
            450,
            Event::TurnDelta {
                text: "La conclusion recommande de reporter le lancement.".into(),
            },
        )
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(450),
                    first_word_ms: None,
                    total_ms: 460,
                },
                error: None,
            },
        )
        .done()
}

/// The model server crashes during a turn, then restarts (ENF-05).
#[must_use]
pub fn failed_turn() -> Vec<EventEnvelope> {
    Script::new(Some("turn-3"))
        .after(
            0,
            Event::TurnStarted {
                input: UserInput::Text {
                    text: "Résume ce PDF".into(),
                },
            },
        )
        .after(
            900,
            Event::ModelHealth {
                health: ModelHealth::Down {
                    reason: "llama-server exited (code 3)".into(),
                },
            },
        )
        .after(
            5,
            Event::TurnEnded {
                status: TurnStatus::Failed,
                latency: LatencyStats {
                    first_token_ms: None,
                    first_word_ms: None,
                    total_ms: 905,
                },
                error: Some("Le modèle s'est arrêté. Redémarrage en cours.".into()),
            },
        )
        .after(
            100,
            Event::ModelHealth {
                health: ModelHealth::Starting,
            },
        )
        .after(
            40_000,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .done()
}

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
                vram_used_mib: Some(15_200),
                vram_total_mib: Some(24_576),
                gpu_percent: Some(1.5),
                tokens_per_second: Some(32.0),
                last_first_word_ms: Some(780),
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
#[allow(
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
            needs_validation: false,
        }],
        announcement: "Je reporte le rappel de dix minutes.".into(),
    };
    let ended = |total_ms| Event::TurnEnded {
        status: TurnStatus::Done,
        latency: LatencyStats {
            first_token_ms: None,
            first_word_ms: Some(180),
            total_ms,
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
                    is_error: false,
                    undo: None,
                },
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

/// Every scenario, by fixture name.
#[must_use]
pub fn all() -> Vec<(&'static str, Vec<EventEnvelope>)> {
    vec![
        ("full_turn", full_turn()),
        ("permission_ask", permission_ask()),
        ("interrupted_turn", interrupted_turn()),
        ("reminder_notice", reminder_notice()),
        ("failed_turn", failed_turn()),
        ("idle_events", idle_events()),
    ]
}

#[cfg(test)]
mod tests {
    /// Writes the scenarios as JSON fixtures for the HUD, next to the
    /// TypeScript bindings (`TS_RS_EXPORT_DIR/fixtures`).
    #[test]
    fn export_fixtures() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir).join("fixtures");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, events) in super::all() {
            let json = serde_json::to_string_pretty(&events).unwrap();
            std::fs::write(dir.join(format!("{name}.json")), json + "\n").unwrap();
        }
    }
}
