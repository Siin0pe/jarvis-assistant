//! The approval a Google server asks before it runs a tool (MCP form
//! elicitation, `input_required`, protocol 2026-07-28): a « oui » on Jarvis's
//! card answers it, for this call only. The core marks the call in
//! `_meta["jarvis/asked"]` when it showed the card.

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

/// The answers to what `asked` requests, when the core showed Jarvis's card
/// for `call` (`approved`). `None` when no card asked it, or when the server
/// asks anything but that yes: Jarvis then answers nothing, and the server
/// runs nothing.
pub(crate) fn answers(approved: bool, asked: Option<InputRequests>) -> Option<InputResponses> {
    if !approved {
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
    use rmcp::model::InputRequiredResult;

    use super::{Value, answers, json};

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
        let answers = answers(true, asked.input_requests).expect("an answer");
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
        assert_eq!(answers(false, asked.input_requests), None);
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
            assert_eq!(answers(true, asked.input_requests), None);
        }
    }
}
