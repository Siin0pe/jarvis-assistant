//! Scripted turns: answered, with a permission card, interrupted, failed.

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::{PlanId, PluginId, ToolCallId};
use crate::model::ModelHealth;
use crate::permission::{
    AlwaysOffer, Decision, PermissionRequest, PlannedCall, ToolPlan, UserDecision,
};
use crate::plugin::{ToolAsk, ToolEffect};
use crate::tool::{ToolCall, ToolOutcome, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState, WakeSource};

use super::script::{Script, text};

fn delete_call(decision: Option<Decision>) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("call-1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.delete".into(),
        arguments: json!({ "path": "C:\\Users\\me\\Documents\\brouillon.docx" }),
        decision,
        summary: Some("Supprimer Documents\\brouillon.docx".into()),
        label: None,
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
        // « Jarvis »: the core tells the wake after the state it caused.
        .after(
            0,
            Event::ListenWoke {
                source: WakeSource::WakeWord,
            },
        )
        .after(
            1_800,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Quelle heure est-il ?".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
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
        // The turn started as the speech ended: 780 ms after both.
        .first_sound(300, 780)
        .after(1_200, Event::SpeechState { speaking: false })
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(crate::Millis::new(400)),
                    first_word_ms: Some(crate::Millis::new(780)),
                    total_ms: crate::Millis::new(1_990),
                },
                error: None,
            },
        )
        .done()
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
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: false,
                leaves: false,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: Some("C:\\Users\\me\\Documents\\brouillon.docx".into()),
            folder: None,
            always: AlwaysOffer::Tool,
            connection: None,
        }],
        announcement: "Je vais supprimer brouillon.docx, je le fais ?".into(),
        untrusted_sources: Vec::new(),
    };
    let request = PermissionRequest::new(plan.clone());
    Script::new(Some("turn-2"))
        .after(
            0,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Supprime mon brouillon".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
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
                    outcome: ToolOutcome::Done,
                    undo: Some(crate::tool::Undo {
                        tool: "files.restore".into(),
                        arguments: json!({ "path": "C:\\Users\\me\\Documents\\brouillon.docx" }),
                        label: "Restaurer brouillon.docx".into(),
                    }),
                    receipt: Some("Supprimé : brouillon.docx".into()),
                    awaits: None,
                    recorded: None,
                    names: None,
                },
                duration_ms: None,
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
                    first_token_ms: Some(crate::Millis::new(600)),
                    first_word_ms: Some(crate::Millis::new(760)),
                    total_ms: crate::Millis::new(4_310),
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
        label: None,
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
                    attachments: None,
                    text: "Résume rapport.pdf".into(),
                },
                lang: Lang::Fr,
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
                    first_token_ms: Some(crate::Millis::new(500)),
                    first_word_ms: None,
                    total_ms: crate::Millis::new(3_250),
                },
                error: None,
            },
        )
        .turn("turn-5")
        .after(
            1,
            Event::TurnStarted {
                input: UserInput::Text {
                    attachments: None,
                    text: "Non, juste la conclusion".into(),
                },
                lang: Lang::Fr,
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
                    first_token_ms: Some(crate::Millis::new(450)),
                    first_word_ms: None,
                    total_ms: crate::Millis::new(460),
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
                    attachments: None,
                    text: "Résume ce PDF".into(),
                },
                lang: Lang::Fr,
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
                    total_ms: crate::Millis::new(905),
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
