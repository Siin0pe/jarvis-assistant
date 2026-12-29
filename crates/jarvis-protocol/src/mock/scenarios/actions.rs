//! The card of each action on the full screen: a reminder created, an edit
//! the user refuses, a file that could not be moved, then an event added to
//! a linked account. Each is worded as the core words it (ADR-0132).

use serde_json::{Value, json};

use crate::event::{Event, EventEnvelope};
use crate::ids::{ConnectionId, PlanId};
use crate::permission::{
    AlwaysOffer, Decision, PermissionReason, PermissionRequest, PlannedCall, ToolPlan, UserDecision,
};
use crate::tool::ToolOutcome::{self, Done, Failed, Refused};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::Lang;

use super::script::{Script, tool_call, tool_result};
use super::states::spoken_request;

/// The account the last action writes to, as `connection.list` names it.
const ACCOUNT: &str = "demo-calendar";

/// One action of the script.
struct Action<'a> {
    id: &'a str,
    plugin: &'a str,
    tool: &'a str,
    arguments: Value,
    /// The step as its card and a receipt of what was not done name it.
    step: &'a str,
    /// Why the core asks before it; `None` for a step it runs at once.
    reason: Option<PermissionReason>,
}

impl Action<'_> {
    fn call(&self, decision: Option<Decision>) -> Event {
        Event::ToolCall {
            call: self.planned(decision).call,
        }
    }

    fn planned(&self, decision: Option<Decision>) -> PlannedCall {
        PlannedCall {
            call: tool_call(
                self.id,
                self.plugin,
                self.tool,
                self.arguments.clone(),
                self.step,
            )(decision),
            summary: self.step.into(),
            read_only: false,
            reason: self.reason,
            needs_validation: self.reason.is_some(),
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }
    }

    fn plan(&self) -> ToolPlan {
        ToolPlan {
            id: PlanId::new(format!("plan-{}", self.id)),
            calls: vec![self.planned(None)],
            announcement: if self.reason.is_some() {
                format!("{}, je le fais ?", self.step)
            } else {
                String::new()
            },
            untrusted_sources: Vec::new(),
        }
    }

    /// The plan, its card when the core asks, and the user's `answer` 2 s later.
    fn announced(&self, script: Script, answer: UserDecision) -> Script {
        let plan = self.plan();
        let script = script.after(600, Event::ToolPlan { plan: plan.clone() });
        if self.reason.is_none() {
            return script;
        }
        let plan_id = plan.id.clone();
        script
            .after(
                5,
                Event::PermissionRequest {
                    request: PermissionRequest::new(plan),
                },
            )
            .after(
                2_000,
                Event::PermissionDecision {
                    plan_id,
                    decision: answer,
                    rejected: vec![],
                },
            )
    }

    /// Its result, `receipt` being the core's words for it.
    fn ended(&self, content: &str, outcome: ToolOutcome, receipt: &str) -> Event {
        let mut event = tool_result(self.id, content, outcome);
        if let Event::ToolResult { result, .. } = &mut event {
            result.receipt = Some(receipt.into());
        }
        event
    }
}

/// The answer, and the turn's end 400 ms later.
fn answered(script: Script, text: &str) -> Script {
    script
        .after(500, Event::TurnDelta { text: text.into() })
        .after(
            400,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(crate::Millis::new(600)),
                    first_word_ms: None,
                    total_ms: crate::Millis::new(4_000),
                },
                error: None,
            },
        )
}

/// The next request, typed 4 s after the last answer.
fn typed(script: Script, turn: &str, text: &str) -> Script {
    script.turn(turn).after(
        4_000,
        Event::TurnStarted {
            input: UserInput::Text {
                text: text.into(),
                attachments: None,
            },
            lang: Lang::Fr,
        },
    )
}

/// Four actions, one per turn: done after 2 s, refused on its card, failed,
/// then done on a linked account.
#[must_use]
pub fn action_cards() -> Vec<EventEnvelope> {
    let allowed = Some(Decision::Allow);
    let reminder = Action {
        id: "call-c1",
        plugin: "jarvis.reminders",
        tool: "reminders.create",
        arguments: json!({ "text": "appeler le garage" }),
        step: "Créer le rappel « appeler le garage »",
        reason: None,
    };
    let script = spoken_request("turn-40", "Rappelle-moi d'appeler le garage demain à 9 h.");
    let script = reminder
        .announced(script, UserDecision::AllowOnce)
        .after(5, reminder.call(allowed))
        .after(
            2_000,
            reminder.ended("Rappel créé.", Done, "Rappel créé : « appeler le garage »"),
        );
    let script = answered(script, "C'est noté pour demain à 9 h.");

    let edit = Action {
        id: "call-c2",
        plugin: "jarvis.office",
        tool: "docx.edit_file",
        arguments: json!({ "path": "C:\\Users\\me\\Documents\\budget.docx" }),
        step: "Modifier budget.docx",
        reason: Some(PermissionReason::EditDocument),
    };
    let script = typed(script, "turn-41", "Remplace 2026 par 2027 dans mon budget");
    let script = edit.announced(script, UserDecision::Deny).after(
        5,
        edit.ended("refused: the user refused", Refused, edit.step),
    );
    let script = answered(script, "D'accord, je ne touche pas à ton budget.");

    let moved = Action {
        id: "call-c3",
        plugin: "jarvis.files",
        tool: "files.move",
        arguments: json!({
            "from": "C:\\Users\\me\\Downloads\\facture.pdf",
            "to": "C:\\Users\\me\\Documents\\Compta",
        }),
        step: "Déplacer facture.pdf vers Compta",
        reason: None,
    };
    let script = typed(script, "turn-42", "Range la facture dans Compta");
    let script = moved
        .announced(script, UserDecision::AllowOnce)
        .after(5, moved.call(allowed))
        .after(
            600,
            moved.ended(
                "facture.pdf est ouvert dans un autre programme.",
                Failed,
                moved.step,
            ),
        );
    let script = answered(
        script,
        "Je n'ai pas pu la déplacer : elle est ouverte dans un autre programme.",
    );

    let owner = ConnectionId::new(ACCOUNT).owner();
    let event = Action {
        id: "call-c4",
        plugin: owner.as_str(),
        tool: "create_event",
        arguments: json!({ "summary": "Dentiste" }),
        step: "Créer un événement",
        reason: Some(PermissionReason::OnlineService),
    };
    let script = typed(
        script,
        "turn-43",
        "Ajoute le dentiste jeudi à 14 h à mon agenda",
    );
    let script = event
        .announced(script, UserDecision::AllowOnce)
        .after(5, event.call(allowed))
        .after(900, event.ended("created", Done, "Événement créé"));
    answered(script, "C'est dans ton agenda, jeudi à 14 h.").done()
}
