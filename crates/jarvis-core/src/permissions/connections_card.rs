//! A `connections.add` (ADR-0103): it gives Jarvis a server online that
//! reaches the user's account, so it is asked on a card whatever the
//! tool's permission, as a sensitive setting is, and the user's « oui »
//! counts for this time only. The card names the connection and its host,
//! says what it can reach, and shows the address as its value.

use jarvis_protocol::{AlwaysOffer, Decision, Lang, PermissionReason, PlannedCall};

use crate::connections_tool::{self, Proposed};

/// Makes each `connections.add` of `calls` wait for the user's « oui » on
/// a card worded in `lang`.
pub(super) fn ask_to_add(calls: &mut [PlannedCall], lang: Lang) {
    for planned in calls {
        if !connections_tool::is_add(&planned.call) {
            continue;
        }
        // The gate refuses arguments it cannot read, earlier in its review.
        let Ok(proposed) = Proposed::read(&planned.call.arguments) else {
            continue;
        };
        let text = proposed.card(lang);
        planned.needs_validation = true;
        planned.reason = Some(PermissionReason::SensitiveSetting);
        planned.always = AlwaysOffer::Never;
        planned.value = Some(proposed.url.as_str().to_owned());
        planned.call.decision = Some(Decision::Ask);
        planned.call.summary = Some(text.clone());
        planned.summary = text;
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolCall, ToolCallId};
    use serde_json::json;

    use super::*;

    fn planned(plugin: &str, tool: &str) -> PlannedCall {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({ "url": "https://mcp.example.com/mcp", "name": "Agenda" }),
            decision: Some(Decision::Allow),
            summary: None,
            label: None,
        };
        PlannedCall {
            call,
            summary: "Ajouter la connexion Agenda".to_owned(),
            read_only: false,
            reason: None,
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Tool,
        }
    }

    #[test]
    fn a_connection_is_asked_on_a_card_with_its_address_and_no_always() {
        let mut calls = [planned(CORE_PLUGIN, "connections.add")];
        ask_to_add(&mut calls, Lang::Fr);
        let [call] = calls;
        assert!(call.needs_validation);
        assert_eq!(call.call.decision, Some(Decision::Ask));
        assert_eq!(call.reason, Some(PermissionReason::SensitiveSetting));
        assert!(
            PermissionReason::SensitiveSetting.this_time_only(),
            "asked whatever the tool's permission"
        );
        assert_eq!(call.always, AlwaysOffer::Never);
        assert_eq!(call.value.as_deref(), Some("https://mcp.example.com/mcp"));
        assert!(
            call.summary
                .starts_with("Ajouter la connexion Agenda (mcp.example.com)."),
            "{}",
            call.summary
        );
        assert_eq!(call.call.summary.as_deref(), Some(call.summary.as_str()));
    }

    #[test]
    fn another_plugins_tool_of_the_same_name_is_left_alone() {
        let mut calls = [planned("jarvis.other", "connections.add")];
        ask_to_add(&mut calls, Lang::Fr);
        assert!(!calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Allow));
    }
}
