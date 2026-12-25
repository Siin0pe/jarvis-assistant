//! What « toujours » adds to `permissions.toml`: the tool's permission set
//! to « Toujours », as in the settings' plugin page (ADR-0084).

use jarvis_protocol::{Decision, PermissionRule, ToolCall};

use super::untrusted;

/// The rule « always allow » adds for `call`: its whole tool allowed, the
/// user's choice being the tool's, not one recipient's or one path's.
/// Nothing for `memory.remember`: each preference is the user's words, and
/// a card asked after text from outside (ADR-0030) is asked again next
/// time. Nothing for `plugins.enable`, `connections.add` nor
/// `connections.link` either: « toujours » would let the model turn any
/// plugin on, add any server, or link an account.
pub(super) fn always_allow(call: &ToolCall) -> Option<PermissionRule> {
    (!untrusted::asked_once(call)).then(|| PermissionRule {
        tool: call.tool.clone(),
        argument: None,
        pattern: None,
        effect: Decision::Allow,
    })
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, PluginId};
    use serde_json::json;

    use super::*;
    use crate::permissions::rules::tests::call;

    fn core_call(tool: &str, arguments: serde_json::Value) -> ToolCall {
        let mut call = call(tool, arguments);
        call.plugin_id = PluginId::new(CORE_PLUGIN);
        call
    }

    #[test]
    fn a_remembered_preference_a_plugin_turned_on_or_a_connection_is_never_allowed_for_good() {
        let remember = core_call("memory.remember", json!({ "text": "sois bref" }));
        assert_eq!(always_allow(&remember), None);
        let enable = core_call("plugins.enable", json!({ "plugin": "jarvis.mail" }));
        assert_eq!(always_allow(&enable), None);
        let add = core_call(
            "connections.add",
            json!({ "url": "https://mcp.example.com/mcp" }),
        );
        assert_eq!(always_allow(&add), None);
        let link = core_call("connections.link", json!({ "account": "gmail" }));
        assert_eq!(always_allow(&link), None);
    }

    /// « Toujours » on a card is the tool's permission, as in « Fonctions »:
    /// a mail sent, an invitation, a deletion, a command and a setting alike.
    #[test]
    fn always_allow_sets_the_whole_tool() {
        for asked in [
            call("mail.send", json!({ "to": "paul@example.org" })),
            call("agenda.create", json!({ "with": "paul@example.org" })),
            call("files.delete", json!({ "path": "/home/me/a.txt" })),
            call("system.run", json!({ "command": "shutdown" })),
            core_call("settings.set", json!({ "key": "theme", "value": "light" })),
        ] {
            let added = always_allow(&asked).expect(&asked.tool);
            assert_eq!(
                added,
                PermissionRule {
                    tool: asked.tool,
                    argument: None,
                    pattern: None,
                    effect: Decision::Allow,
                }
            );
        }
    }
}
