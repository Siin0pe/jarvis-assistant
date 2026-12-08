//! The policy of a call no manifest describes: the core's own tools, and a
//! plugin tool its manifest leaves out.

use jarvis_protocol::{CORE_PLUGIN, ToolCall, ToolPolicy};

use crate::settings_tool::SETTINGS_SET;

/// A tool that only reads or shows, with nothing to confirm.
fn reads(tool: &str) -> ToolPolicy {
    ToolPolicy {
        name: tool.to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: true,
        summary: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
    }
}

/// The policy of the core's own tools: they only read or show, except
/// `settings.set` (JAR-192), a step like any other, whose « always » covers
/// one setting only (ADR-0010).
pub(in crate::permissions) fn core_policy(tool: &str) -> ToolPolicy {
    if tool != SETTINGS_SET {
        return reads(tool);
    }
    ToolPolicy {
        read_only: false,
        summary: Some("Changer le réglage {/key} : {/value}".to_owned()),
        always_allow_by: Some("/key".to_owned()),
        ..reads(tool)
    }
}

/// The policy of a plugin tool its manifest does not describe: it may change
/// something, has no reason to confirm, and its result is taken for text
/// from outside (ADR-0030): what it returns is not known.
pub(in crate::permissions) fn unknown_policy(tool: &str) -> ToolPolicy {
    ToolPolicy {
        read_only: false,
        untrusted_output: true,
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
        assert!(
            set.summary
                .as_deref()
                .is_some_and(|summary| summary.contains("{/key}"))
        );
        assert!(!set.untrusted_output);
    }

    #[test]
    fn a_tool_no_manifest_describes_may_change_and_returns_text_from_outside() {
        let unknown = unknown_policy("mail.read");
        assert!(!unknown.read_only);
        assert!(unknown.untrusted_output, "what it returns is not known");
        assert_eq!(unknown.confirm, None);
        assert!(unknown.paths.is_empty() && unknown.always_allow_by.is_none());
    }

    #[test]
    fn only_the_core_plugin_is_the_cores() {
        assert!(is_core(&call(CORE_PLUGIN, "ui.show")));
        assert!(!is_core(&call("jarvis.mail", "ui.show")));
    }
}
