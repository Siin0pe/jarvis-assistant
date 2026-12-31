//! A `plugins.enable` that names a plugin the user left off (ADR-0099): it
//! widens what the model may do, so it is asked on a card whatever the
//! tool's permission, as a sensitive setting is, and the user's « oui »
//! counts for this time only. The card names the plugin as the settings show it.

use jarvis_protocol::{AlwaysOffer, Decision, PermissionReason, PlannedCall};

use crate::agent::PlanFacts;
use crate::messages;
use crate::plugins_tool;

/// Makes each `plugins.enable` of `calls` that turns on a plugin the user
/// left off (`facts.plugins_off`) wait for the user's « oui » on a card.
pub(super) fn ask_to_turn_on(calls: &mut [PlannedCall], facts: &PlanFacts<'_>) {
    for planned in calls {
        if !plugins_tool::is_enable(&planned.call) {
            continue;
        }
        let Some(name) = facts.plugins_off.get(&planned.call.id) else {
            continue;
        };
        let text = messages::turn_on_named_plugin(facts.lang, name);
        planned.needs_validation = true;
        planned.reason = Some(PermissionReason::SensitiveSetting);
        planned.always = AlwaysOffer::Never;
        planned.value = None;
        planned.call.decision = Some(Decision::Ask);
        planned.call.summary = Some(text.clone());
        planned.summary = text;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use jarvis_protocol::{CORE_PLUGIN, Lang, PluginId, ToolAsk, ToolCall, ToolCallId, ToolEffect};
    use serde_json::json;

    use super::{AlwaysOffer, Decision, PermissionReason, PlanFacts, PlannedCall, ask_to_turn_on};

    fn planned(id: &str, plugin: &str, tool: &str) -> PlannedCall {
        let call = ToolCall {
            id: ToolCallId::new(id),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({ "plugin": "jarvis.files" }),
            decision: Some(Decision::Allow),
            summary: None,
            label: None,
        };
        PlannedCall {
            call,
            summary: "Activer la fonction files".to_owned(),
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
            always: AlwaysOffer::Tool,
            connection: None,
        }
    }

    /// `off` also holds the names the card shows, keyed by the call id.
    fn facts<'a>(
        lang: Lang,
        settings_now: &'a HashMap<ToolCallId, serde_json::Value>,
        off: &'a HashMap<ToolCallId, String>,
    ) -> PlanFacts<'a> {
        PlanFacts {
            lang,
            untrusted_sources: &[],
            settings_now,
            plugins_off: off,
            named: off,
            earlier_ids: &[],
            found: &[],
        }
    }

    #[test]
    fn a_plugin_left_off_is_asked_on_a_card_once_under_its_name() {
        let off = HashMap::from([(ToolCallId::new("c1"), "Fichiers".to_owned())]);
        let mut calls = [planned("c1", CORE_PLUGIN, "plugins.enable")];
        ask_to_turn_on(&mut calls, &facts(Lang::Fr, &HashMap::new(), &off));
        let [call] = calls;
        assert!(call.needs_validation);
        assert_eq!(call.call.decision, Some(Decision::Ask));
        assert_eq!(call.reason, Some(PermissionReason::SensitiveSetting));
        assert!(
            PermissionReason::SensitiveSetting.this_time_only(),
            "asked whatever the tool's permission"
        );
        assert_eq!(call.always, AlwaysOffer::Never);
        assert_eq!(call.summary, "Activer la fonction Fichiers");
        assert_eq!(
            call.call.summary.as_deref(),
            Some("Activer la fonction Fichiers")
        );
    }

    #[test]
    fn the_card_is_worded_in_the_turns_language() {
        let off = HashMap::from([(ToolCallId::new("c1"), "Fichiers".to_owned())]);
        let mut calls = [planned("c1", CORE_PLUGIN, "plugins.enable")];
        ask_to_turn_on(&mut calls, &facts(Lang::En, &HashMap::new(), &off));
        assert_eq!(calls[0].summary, "Turn on the Fichiers plugin");
    }

    #[test]
    fn a_restart_and_another_step_are_left_alone() {
        let off = HashMap::from([(ToolCallId::new("c2"), "Fichiers".to_owned())]);
        let mut calls = [
            planned("c1", CORE_PLUGIN, "plugins.enable"),
            planned("c2", "jarvis.other", "plugins.enable"),
        ];
        ask_to_turn_on(&mut calls, &facts(Lang::Fr, &HashMap::new(), &off));
        for call in &calls {
            assert!(!call.needs_validation, "{call:?}");
            assert_eq!(call.call.decision, Some(Decision::Allow));
        }
    }
}
