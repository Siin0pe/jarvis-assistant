//! The policy of the core's own tools, which no manifest describes.

use jarvis_protocol::{CORE_PLUGIN, ToolCall, ToolLabel, ToolPolicy};

use crate::memory_tool::MEMORY_REMEMBER;
use crate::plugins_tool::PLUGINS_ENABLE;
use crate::settings_tool::SETTINGS_SET;

/// A tool that only reads or shows, with nothing to confirm.
fn reads(tool: &str) -> ToolPolicy {
    ToolPolicy {
        name: tool.to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: true,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        label: core_label(tool),
    }
}

/// The label of one of the core's tools, which no manifest declares; a test
/// holds one for each of `CORE_TOOLS` (JAR-238).
fn core_label(tool: &str) -> Option<ToolLabel> {
    let (en, fr) = match tool {
        "ui.show" => ("Show a view", "Afficher une vue"),
        "load_skill" => ("Read a skill", "Lire une compétence"),
        "settings.get" => ("Read the settings", "Lire les réglages"),
        SETTINGS_SET => ("Change a setting", "Changer un réglage"),
        MEMORY_REMEMBER => ("Remember a preference", "Retenir une préférence"),
        PLUGINS_ENABLE => ("Restart a plugin", "Réactiver un plugin"),
        _ => return None,
    };
    Some(ToolLabel {
        en: en.to_owned(),
        fr: fr.to_owned(),
    })
}

/// The policy of the core's own tools: they only read or show, except
/// `settings.set` (JAR-192), `memory.remember` (JAR-177) and `plugins.enable`
/// (JAR-176), steps like any other. « Always » covers one setting only
/// (ADR-0010), and nothing for a preference: each one is the user's words.
pub(in crate::permissions) fn core_policy(tool: &str) -> ToolPolicy {
    if tool == MEMORY_REMEMBER {
        return ToolPolicy {
            read_only: false,
            summary: Some("me souvenir de « {/text} »".to_owned()),
            always_allow_by: Some("/text".to_owned()),
            ..reads(tool)
        };
    }
    if tool == PLUGINS_ENABLE {
        return ToolPolicy {
            read_only: false,
            summary: Some("Réactiver le plugin {/plugin}".to_owned()),
            ..reads(tool)
        };
    }
    if tool != SETTINGS_SET {
        return reads(tool);
    }
    ToolPolicy {
        read_only: false,
        // No template: `settings_card` words each change (JAR-214).
        always_allow_by: Some("/key".to_owned()),
        ..reads(tool)
    }
}

/// Whether `call` is one of the core's own tools.
pub(in crate::permissions) fn is_core(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use serde_json::json;

    use super::*;

    fn call(plugin: &str, tool: &str) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({}),
            decision: None,
            summary: None,
            label: None,
        }
    }

    #[test]
    fn every_core_tool_has_a_label_in_both_languages() {
        for tool in jarvis_protocol::CORE_TOOLS {
            let label = core_policy(tool).label.expect(tool);
            assert!(!label.en.is_empty() && !label.fr.is_empty(), "{tool}");
            assert_ne!(label.en, label.fr, "{tool}");
        }
    }

    #[test]
    fn a_core_tool_only_reads_except_changing_a_setting() {
        let show = core_policy("ui.show");
        assert!(show.read_only);
        assert_eq!(show.confirm, None);
        assert_eq!(show.summary, None);
        assert!(!show.untrusted_output);

        let set = core_policy(SETTINGS_SET);
        assert!(!set.read_only, "a change is a step like any other");
        assert_eq!(set.always_allow_by.as_deref(), Some("/key"));
        assert!(!set.untrusted_output);
    }

    #[test]
    fn only_the_core_plugin_is_the_cores() {
        assert!(is_core(&call(CORE_PLUGIN, "ui.show")));
        assert!(!is_core(&call("jarvis.mail", "ui.show")));
    }

    #[test]
    fn a_remembered_preference_is_a_step_with_no_always() {
        let remember = core_policy(MEMORY_REMEMBER);
        assert!(!remember.read_only, "it writes the memory");
        assert_eq!(remember.confirm, None);
        assert_eq!(remember.always_allow_by.as_deref(), Some("/text"));
        assert!(
            remember
                .summary
                .as_deref()
                .is_some_and(|summary| summary.contains("{/text}")),
            "{remember:?}"
        );
        assert!(!remember.untrusted_output, "the core's own tool");
    }
}
