//! The full screen's board (`01-plein-ecran.png`, JAR-144): a turn whose
//! steps fill the Activity panel. Three read-only steps run at once, one of
//! them fails; then a command waits for the user's « oui » on its card, runs
//! and reports its progress, and Jarvis answers.

use serde_json::{Value, json};

use crate::event::{Event, EventEnvelope};
use crate::ids::{PlanId, PluginId, ToolCallId};
use crate::permission::{
    Decision, PermissionReason, PermissionRequest, PlannedCall, ToolPlan, UserDecision,
};
use crate::tool::{ToolCall, ToolResult};
use crate::turn::{LatencyStats, TurnStatus};

use super::script::text;
use super::states::spoken_request;

/// A call of `plugin`'s `tool`, with the summary the core fills in.
fn call(id: &str, plugin: &str, tool: &str, arguments: Value, summary: &str) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(id),
        plugin_id: PluginId::new(plugin),
        tool: tool.into(),
        arguments,
        decision: Some(Decision::Allow),
        summary: Some(summary.into()),
    }
}

fn result(id: &str, content: &str, is_error: bool) -> Event {
    Event::ToolResult {
        result: ToolResult {
            call_id: ToolCallId::new(id),
            content: text(content),
            is_error,
            undo: None,
        },
    }
}

/// Read-only steps run without a plan (ADR-0010); the command is announced,
/// asked on a card, allowed once, then run.
#[must_use]
pub fn activity_turn() -> Vec<EventEnvelope> {
    let build = call(
        "call-a1",
        "jarvis.dev",
        "ci.status",
        json!({}),
        "État du dernier build",
    );
    let ci_log = call(
        "call-a2",
        "jarvis.files",
        "files.read",
        json!({ "path": "logs/ci.log" }),
        "Lecture de logs/ci.log",
    );
    let test_log = call(
        "call-a3",
        "jarvis.files",
        "files.read",
        json!({ "path": "logs/test.log" }),
        "Lecture de logs/test.log",
    );
    let npm_test = |decision| ToolCall {
        decision,
        ..call(
            "call-a4",
            "jarvis.dev",
            "shell.run",
            json!({ "command": "npm", "args": ["test"] }),
            "Lancer npm test",
        )
    };
    let plan = ToolPlan {
        id: PlanId::new("plan-a"),
        calls: vec![PlannedCall {
            call: npm_test(Some(Decision::Ask)),
            summary: "Lancer npm test".into(),
            read_only: false,
            reason: Some(PermissionReason::SystemCommand),
            needs_validation: true,
        }],
        announcement: "Je vais lancer npm test.".into(),
        untrusted_sources: Vec::new(),
    };
    let request = PermissionRequest { plan: plan.clone() };
    spoken_request(
        "turn-20",
        "Cherche les derniers résultats du build et résume-moi les erreurs.",
    )
    .after(400, Event::ToolCall { call: build })
    .after(1, Event::TurnWorking)
    .after(
        400,
        result("call-a1", "Build 412 : 2 tests en échec.", false),
    )
    .after(5, Event::ToolCall { call: ci_log })
    .after(150, result("call-a2", "logs/ci.log est introuvable.", true))
    .after(5, Event::ToolCall { call: test_log })
    .after(
        100,
        result("call-a3", "2 échecs : délai de connexion dépassé.", false),
    )
    .after(600, Event::ToolPlan { plan })
    .after(5, Event::PermissionRequest { request })
    .after(150, Event::SpeechState { speaking: true })
    .after(1_400, Event::SpeechState { speaking: false })
    .after(
        1_200,
        Event::PermissionDecision {
            plan_id: PlanId::new("plan-a"),
            decision: UserDecision::AllowOnce,
            rejected: vec![],
        },
    )
    .after(
        5,
        Event::ToolCall {
            call: npm_test(Some(Decision::Allow)),
        },
    )
    .after(
        800,
        Event::ToolProgress {
            call_id: ToolCallId::new("call-a4"),
            message: Some("12 tests sur 40".into()),
            progress: Some(12.0),
            total: Some(40.0),
        },
    )
    .after(1_500, result("call-a4", "38 réussis, 2 en échec.", false))
    .after(
        500,
        Event::TurnDelta {
            text:
                "Deux tests d'intégration échouent, tous deux sur le délai de connexion à la base."
                    .into(),
        },
    )
    .first_sound(200, 1_300)
    .after(3_000, Event::SpeechState { speaking: false })
    .after(
        10,
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats {
                first_token_ms: Some(6_220),
                first_word_ms: Some(1_300),
                total_ms: 9_430,
            },
            error: None,
        },
    )
    .done()
}
