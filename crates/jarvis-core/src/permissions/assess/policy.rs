//! The policy of a call no manifest describes: the core's own tools, and a
//! plugin tool its manifest leaves out.

use jarvis_protocol::{CORE_PLUGIN, ToolCall, ToolPolicy};

use crate::settings_tool::SETTINGS_SET;

/// The policy of the core's own tools: they only read or show, except
/// `settings.set` (JAR-192), a step like any other, whose « always » covers
/// one setting only (ADR-0010).
pub(in crate::permissions) fn core_policy(tool: &str) -> ToolPolicy {
    let changes = tool == SETTINGS_SET;
    ToolPolicy {
        name: tool.to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: !changes,
        summary: changes.then(|| "Changer le réglage {/key} : {/value}".to_owned()),
        paths: Vec::new(),
        always_allow_by: changes.then(|| "/key".to_owned()),
        untrusted_output: false,
    }
}

/// The policy of a plugin tool its manifest does not describe: it may change
/// something, has no reason to confirm, and its result is taken for text
/// from outside (ADR-0030): what it returns is not known.
pub(in crate::permissions) fn unknown_policy(tool: &str) -> ToolPolicy {
    ToolPolicy {
        read_only: false,
        untrusted_output: true,
        ..core_policy(tool)
    }
}

/// Whether `call` is one of the core's own tools.
pub(in crate::permissions) fn is_core(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN
}
