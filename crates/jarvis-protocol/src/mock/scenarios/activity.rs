//! The full screen's board (`01-plein-ecran.png`): a turn whose
//! steps fill the Activity panel. Three read-only steps run at once, two
//! of them reads of one tool, one of which fails; then a command waits for
//! the user's « oui » on its card, runs and reports its progress, and Jarvis
//! answers.

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::{PlanId, ToolCallId};
use crate::permission::{
    AlwaysOffer, Decision, PermissionRequest, PlannedCall, ToolPlan, UserDecision,
};
use crate::plugin::{ToolAsk, ToolEffect};
use crate::tool::ToolOutcome::{Done, Failed};
use crate::tool::{ToolCall, ToolContent, ToolLabel};
use crate::turn::{LatencyStats, TurnStatus};

use super::script::{tool_call, tool_result};
use super::states::spoken_request;

/// Read-only steps run without a plan (ADR-0239); the command is announced,
/// asked on a card, allowed once, then run.
#[must_use]
pub fn activity_turn() -> Vec<EventEnvelope> {
    let allowed = Some(Decision::Allow);
    let build = tool_call(
        "call-a1",
        "jarvis.dev",
        "ci.status",
        json!({}),
        "État du dernier build",
    );
    // Two reads of one tool in a row: the Activity panel lists them in one box.
    let read = |id: &str, path: &str| ToolCall {
        label: Some(ToolLabel::en_fr("Read a file", "Lire un fichier")),
        ..tool_call(
            id,
            "jarvis.files",
            "files.read",
            json!({ "path": path }),
            &format!("Lire {path}"),
        )(allowed)
    };
    let npm_test = tool_call(
        "call-a4",
        "jarvis.dev",
        "shell.run",
        json!({ "command": "npm", "args": ["test"] }),
        "Lancer npm test",
    );
    let plan = card(npm_test(Some(Decision::Ask)));
    let request = PermissionRequest {
        plan: plan.clone(),
        always: AlwaysOffer::Never,
        spoken_yes: true,
        links: None,
    };
    let decision = Event::PermissionDecision {
        plan_id: PlanId::new("plan-a"),
        decision: UserDecision::AllowOnce,
        rejected: vec![],
    };
    let answer =
        "Deux tests d'intégration échouent, tous deux sur le délai de connexion à la base.";
    spoken_request(
        "turn-20",
        "Cherche les derniers résultats du build et résume-moi les erreurs.",
    )
    .after(
        400,
        Event::ToolCall {
            call: build(allowed),
        },
    )
    .after(1, Event::TurnWorking)
    .after(400, sourced_result())
    .after(
        5,
        Event::ToolCall {
            call: read("call-a2", "logs/ci.log"),
        },
    )
    .after(
        150,
        tool_result("call-a2", "logs/ci.log est introuvable.", Failed),
    )
    .after(
        5,
        Event::ToolCall {
            call: read("call-a3", "logs/test.log"),
        },
    )
    .after(
        100,
        tool_result("call-a3", "2 échecs : délai de connexion dépassé.", Done),
    )
    .after(600, Event::ToolPlan { plan })
    .after(5, Event::PermissionRequest { request })
    .after(150, Event::SpeechState { speaking: true })
    .after(1_400, Event::SpeechState { speaking: false })
    .after(1_200, decision)
    .after(
        5,
        Event::ToolCall {
            call: npm_test(allowed),
        },
    )
    .after(800, progress())
    .after(
        1_500,
        tool_result("call-a4", "38 réussis, 2 en échec.", Done),
    )
    .after(
        500,
        Event::TurnDelta {
            text: answer.into(),
        },
    )
    .first_sound(200, 1_300)
    .after(3_000, Event::SpeechState { speaking: false })
    .after(10, ended())
    .done()
}

/// The build's result, with the pages read for it, the mockup's three.
fn sourced_result() -> Event {
    let pages = [
        ("https://github.com/jarvis/ci", "Statut de la CI du projet"),
        (
            "https://jestjs.io/docs/troubleshooting",
            "Délais de connexion dans Jest",
        ),
        (
            "https://www.postgresql.org/docs/current/runtime-config-connection.html",
            "Pool de connexions PostgreSQL",
        ),
    ];
    let mut event = tool_result("call-a1", "Build 412 : 2 tests en échec.", Done);
    if let Event::ToolResult { result, .. } = &mut event {
        result
            .content
            .extend(pages.map(|(uri, title)| ToolContent::ResourceLink {
                uri: uri.into(),
                name: title.into(),
                title: Some(title.into()),
                description: None,
                mime_type: None,
            }));
    }
    event
}

/// The card of `npm test`: a system command, asked every time.
fn card(call: ToolCall) -> ToolPlan {
    ToolPlan {
        id: PlanId::new("plan-a"),
        calls: vec![PlannedCall {
            call,
            summary: "Lancer npm test".into(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: true,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: None,
            folder: None,
            // A system command is never allowed for good (ADR-0240).
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: "Je vais lancer npm test, je le fais ?".into(),
        untrusted_sources: Vec::new(),
    }
}

/// The turn's end: the first word heard 1.3 s after the request.
fn ended() -> Event {
    Event::TurnEnded {
        status: TurnStatus::Done,
        latency: LatencyStats {
            first_token_ms: Some(crate::Millis::new(6_220)),
            first_word_ms: Some(crate::Millis::new(1_300)),
            total_ms: crate::Millis::new(9_430),
        },
        error: None,
    }
}

/// `npm test` a third of the way.
fn progress() -> Event {
    Event::ToolProgress {
        call_id: ToolCallId::new("call-a4"),
        message: Some("12 tests sur 40".into()),
        progress: Some(12.0),
        total: Some(40.0),
    }
}
