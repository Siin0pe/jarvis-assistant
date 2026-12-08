//! A step that follows text from outside (ADR-0030): the model may have been
//! steered by that text. `memory.remember` then asks a card, never runs
//! direct (JAR-177), and the answer counts once: the plan already names the
//! sources, and a lasting rule would keep what that text may have chosen.

use jarvis_protocol::{AlwaysOffer, Decision, PlannedCall};

use crate::memory_tool;

/// Makes each `memory.remember` of `calls` wait for a card, when the turn
/// read text from outside (`untrusted_sources`).
pub(super) fn ask_remember_after_untrusted(
    calls: &mut [PlannedCall],
    untrusted_sources: &[String],
) {
    if untrusted_sources.is_empty() {
        return;
    }
    for call in calls {
        if memory_tool::is_remember(&call.call) {
            call.needs_validation = true;
            call.always = AlwaysOffer::Never;
            call.call.decision = Some(Decision::Ask);
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolCall, ToolCallId};
    use serde_json::json;

    use super::*;
    use crate::permissions::assess::core_policy;

    fn planned(tool: &str, plugin: &str) -> PlannedCall {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({ "text": "sois bref" }),
            decision: Some(Decision::Allow),
            summary: None,
        };
        PlannedCall {
            call,
            summary: tool.to_owned(),
            read_only: false,
            reason: None,
            needs_validation: false,
            value: Some("sois bref".to_owned()),
            folder: None,
            always: AlwaysOffer::Value,
        }
    }

    #[test]
    fn a_preference_after_clean_text_runs_as_it_is() {
        let mut calls = [planned("memory.remember", CORE_PLUGIN)];
        ask_remember_after_untrusted(&mut calls, &[]);
        assert!(!calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Allow));
        let policy = core_policy("memory.remember");
        assert_eq!(policy.name, "memory.remember", "the policy exists");
    }

    #[test]
    fn a_preference_after_text_from_outside_is_asked_once() {
        let mut calls = [planned("memory.remember", CORE_PLUGIN)];
        ask_remember_after_untrusted(&mut calls, &["web.fetch".to_owned()]);
        assert!(calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Ask));
        assert_eq!(calls[0].always, AlwaysOffer::Never);
        assert_eq!(calls[0].value.as_deref(), Some("sois bref"));
    }

    #[test]
    fn another_step_and_another_plugins_remember_are_left_alone() {
        let mut calls = [
            planned("settings.set", CORE_PLUGIN),
            planned("memory.remember", "jarvis.other"),
        ];
        ask_remember_after_untrusted(&mut calls, &["web.fetch".to_owned()]);
        for call in &calls {
            assert!(!call.needs_validation, "{call:?}");
            assert_eq!(call.call.decision, Some(Decision::Allow));
        }
    }
}
