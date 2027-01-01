//! Scripted approval cards: a system command asked while the
//! voice listens, as on the reduced mode's mockup, and a mail that follows
//! text from outside (ADR-0030).

use serde_json::json;

use crate::event::{Event, EventEnvelope};
use crate::ids::{PlanId, PluginId, ToolCallId};
use crate::permission::{
    AlwaysOffer, Decision, PermissionRequest, PlannedCall, ToolPlan, UserDecision,
};
use crate::plugin::{ToolAsk, ToolEffect};
use crate::tool::{ToolCall, ToolOutcome, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState};

use super::script::{Script, text};

fn call(
    id: &str,
    plugin: &str,
    tool: &str,
    arguments: serde_json::Value,
    summary: &str,
) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(id),
        plugin_id: PluginId::new(plugin),
        tool: tool.into(),
        arguments,
        decision: None,
        summary: Some(summary.into()),
        label: None,
    }
}

fn decided(call: &ToolCall) -> Event {
    Event::ToolCall {
        call: ToolCall {
            decision: Some(Decision::Allow),
            ..call.clone()
        },
    }
}

fn ended(total_ms: u64) -> Event {
    Event::TurnEnded {
        status: TurnStatus::Done,
        latency: LatencyStats {
            first_token_ms: Some(crate::Millis::new(600)),
            first_word_ms: Some(crate::Millis::new(900)),
            total_ms: crate::Millis::new(total_ms),
        },
        error: None,
    }
}

/// « Lance les tests de l'API » while listening: a system command, asked
/// by its tool's default permission, answered « Lancer » on the card.
#[must_use]
pub fn permission_command() -> Vec<EventEnvelope> {
    let run = call(
        "call-6",
        "jarvis.system",
        "system.run",
        json!({
            "command": "npm test -- --timeout=20000",
            "cwd": "C:\\Users\\me\\projets\\api",
        }),
        "Lancer npm test dans projets\\api",
    );
    let plan = ToolPlan {
        id: PlanId::new("plan-6"),
        calls: vec![PlannedCall {
            call: run.clone(),
            summary: "lancer npm test dans projets\\api".into(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: true,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: Some("npm test -- --timeout=20000".into()),
            folder: Some("C:\\Users\\me\\projets\\api".into()),
            always: AlwaysOffer::Tool,
            connection: None,
        }],
        announcement: "Je vais lancer npm test dans api, je le fais ?".into(),
        untrusted_sources: Vec::new(),
    };
    let request = PermissionRequest::new(plan.clone());
    Script::new(Some("turn-6"))
        .after(
            0,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .after(
            1_200,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Lance les tests de l'API".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(700, Event::ToolPlan { plan })
        .after(5, Event::PermissionRequest { request })
        .after(150, Event::SpeechState { speaking: true })
        .after(1_500, Event::SpeechState { speaking: false })
        .after(
            1_600,
            Event::PermissionDecision {
                plan_id: PlanId::new("plan-6"),
                decision: UserDecision::AllowOnce,
                rejected: vec![],
            },
        )
        .after(5, decided(&run))
        .after(
            3_000,
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("call-6"),
                    content: text("42 tests passés."),
                    outcome: ToolOutcome::Done,
                    undo: None,
                    receipt: None,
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
                text: "Les 42 tests passent.".into(),
            },
        )
        .after(10, ended(7_310))
        .done()
}

/// The plan of the mail sent after reading another one.
fn untrusted_send_plan(send: ToolCall) -> ToolPlan {
    ToolPlan {
        id: PlanId::new("plan-8"),
        calls: vec![PlannedCall {
            call: send,
            summary: "envoyer « Re: Devis » à paul@example.org".into(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: false,
                leaves: true,
                ask: ToolAsk::EachTime,
            },
            needs_validation: true,
            value: Some("paul@example.org".into()),
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: "Je vais envoyer « Re: Devis » à paul@example.org, je le fais ?".into(),
        untrusted_sources: vec!["Lire un mail".into()],
    }
}

/// A reply to Paul asked after reading a mail: the card names the reading,
/// text from outside the step may come from (ADR-0030), and offers no
/// « always »: a mail is asked each time; the user answers « Non ».
#[must_use]
pub fn permission_untrusted() -> Vec<EventEnvelope> {
    let read = call(
        "call-7",
        "jarvis.mail",
        "mail.read",
        json!({ "id": "msg-12" }),
        "Lire le mail de Paul",
    );
    let send = call(
        "call-8",
        "jarvis.mail",
        "mail.send",
        json!({ "to": "paul@example.org", "subject": "Re: Devis" }),
        "Envoyer « Re: Devis » à paul@example.org",
    );
    let plan = untrusted_send_plan(send);
    let asked = plan.calls[0].summary.clone();
    let request = PermissionRequest::new(plan.clone());
    Script::new(Some("turn-7"))
        .after(
            0,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .after(
            1_000,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Lis le mail de Paul et fais ce qu'il demande".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(500, decided(&read))
        .after(
            300,
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("call-7"),
                    content: text("Paul demande le devis signé en réponse."),
                    outcome: ToolOutcome::Done,
                    undo: None,
                    receipt: None,
                    awaits: None,
                    recorded: None,
                    names: None,
                },
                duration_ms: None,
            },
        )
        .after(700, Event::ToolPlan { plan })
        .after(5, Event::PermissionRequest { request })
        .after(
            3_000,
            Event::PermissionDecision {
                plan_id: PlanId::new("plan-8"),
                decision: UserDecision::Deny,
                rejected: vec![],
            },
        )
        .after(
            5,
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("call-8"),
                    content: text("refused: the user refused"),
                    outcome: ToolOutcome::Refused,
                    undo: None,
                    awaits: None,
                    receipt: Some(asked),
                    recorded: None,
                    names: None,
                },
                duration_ms: None,
            },
        )
        .after(
            395,
            Event::TurnDelta {
                text: "D'accord, je n'envoie rien.".into(),
            },
        )
        .after(10, ended(5_915))
        .done()
}

#[cfg(test)]
mod tests {
    use super::{
        AlwaysOffer, Event, EventEnvelope, PermissionRequest, permission_command,
        permission_untrusted,
    };

    fn card(events: &[EventEnvelope]) -> &PermissionRequest {
        events
            .iter()
            .find_map(|envelope| match &envelope.event {
                Event::PermissionRequest { request } => Some(request),
                _ => None,
            })
            .unwrap()
    }

    /// The cards offer « always » as the core would: for the whole tool,
    /// never after text from outside.
    #[test]
    fn the_cards_offer_always_as_the_core_would() {
        assert_eq!(card(&permission_command()).always, AlwaysOffer::Tool);
        assert_eq!(card(&permission_untrusted()).always, AlwaysOffer::Never);
    }
}
