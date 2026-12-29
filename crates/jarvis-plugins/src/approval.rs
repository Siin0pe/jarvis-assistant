//! The approval a server asks before it runs a tool (MCP form elicitation,
//! `input_required`, protocol 2026-07-28; ADR-0122). Google's servers ask
//! one before a mail leaves. Jarvis shows its own card first, filled with
//! the call's real arguments: a « oui » on it answers the server too, for
//! this call only. Nothing else ever answers yes.

use jarvis_protocol::{Decision, ToolCall};
use rmcp::model::{
    ElicitRequestParams, ElicitResult, ElicitationAction, InputRequest, InputRequests,
    InputResponses,
};
use serde_json::{Value, json};

/// The choice that runs this call once and records no lasting rule
/// (<https://developers.google.com/workspace/guides/mcp-elicitation>).
const ALLOW_ONCE: &str = "ALLOW_ONCE";

/// What the model reads when the server asked and no card was shown.
pub(crate) const NOT_CONFIRMED: &str = "Nothing was done: the service wants the user's \
    confirmation for this action, and the user was not asked. Tell the user to set this tool to \
    « Demander » in Fonctions, then ask again.";

/// The answers to what `asked` requests, when the user said yes to `call` on
/// a card. `None` when no card asked it, or when the server asks anything
/// but that yes: Jarvis then answers nothing, and the server runs nothing.
pub(crate) fn answers(call: &ToolCall, asked: Option<InputRequests>) -> Option<InputResponses> {
    // The gate sets `Ask` on a call it showed, and a call the user refused
    // never gets here.
    if call.decision != Some(Decision::Ask) {
        return None;
    }
    asked
        .filter(|requests| !requests.is_empty())?
        .into_iter()
        .map(|(key, request)| Some((key, allow_once(&request)?)))
        .collect()
}

/// « Allow once » for `request`: a form whose only field offers it.
fn allow_once(request: &InputRequest) -> Option<Value> {
    let InputRequest::Elicitation(elicitation) = request else {
        return None;
    };
    let ElicitRequestParams::FormElicitationParams {
        requested_schema, ..
    } = &elicitation.params
    else {
        return None;
    };
    let schema = serde_json::to_value(requested_schema).ok()?;
    let mut fields = schema.get("properties")?.as_object()?.iter();
    let (Some((name, field)), None) = (fields.next(), fields.next()) else {
        return None;
    };
    let offered = field
        .get("enum")?
        .as_array()?
        .iter()
        .any(|choice| choice == ALLOW_ONCE);
    if !offered {
        return None;
    }
    let accepted =
        ElicitResult::new(ElicitationAction::Accept).with_content(json!({ name: ALLOW_ONCE }));
    serde_json::to_value(accepted).ok()
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use rmcp::model::InputRequiredResult;

    use super::{Decision, ToolCall, Value, answers, json};

    fn call(decision: Option<Decision>) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("mcp:mail"),
            tool: "send_message".to_owned(),
            arguments: json!({}),
            decision,
            summary: None,
            label: None,
        }
    }

    fn asked(properties: &Value) -> InputRequiredResult {
        serde_json::from_value(json!({
            "resultType": "input_required",
            "requestState": "sealed",
            "inputRequests": { "approval_choice": {
                "method": "elicitation/create",
                "params": {
                    "mode": "form",
                    "message": "Send?",
                    "requestedSchema": { "type": "object", "properties": properties },
                },
            } },
        }))
        .expect("the approval Google's guide shows")
    }

    fn choices(choices: &[&str]) -> Value {
        json!({ "approval_choice": { "type": "string", "enum": choices, "enumNames": choices } })
    }

    #[test]
    fn a_yes_on_the_card_allows_this_call_once() {
        let asked = asked(&choices(&["ALLOW_ONCE", "ALLOW_TOOL_ALWAYS", "DENY_ONCE"]));
        let answers = answers(&call(Some(Decision::Ask)), asked.input_requests).expect("an answer");
        assert_eq!(
            answers.get("approval_choice"),
            Some(&json!({
                "action": "accept",
                "content": { "approval_choice": "ALLOW_ONCE" },
            }))
        );
    }

    #[test]
    fn a_call_no_card_asked_is_never_approved() {
        let asked = asked(&choices(&["ALLOW_ONCE", "DENY_ONCE"]));
        for decision in [None, Some(Decision::Allow), Some(Decision::Deny)] {
            assert_eq!(
                answers(&call(decision), asked.input_requests.clone()),
                None,
                "{decision:?}"
            );
        }
    }

    #[test]
    fn any_other_question_gets_no_answer() {
        for properties in [
            choices(&["ALLOW_TOOL_ALWAYS", "DENY_ONCE"]),
            json!({ "password": { "type": "string" } }),
            json!({
                "approval_choice": { "type": "string", "enum": ["ALLOW_ONCE"] },
                "password": { "type": "string" },
            }),
        ] {
            let asked = asked(&properties);
            assert_eq!(
                answers(&call(Some(Decision::Ask)), asked.input_requests),
                None
            );
        }
    }
}
