//! The labels of the core's own tools, which no manifest declares. A leaf:
//! the permission gate puts them on a step, and the orchestrator writes
//! them in an answer in place of the tools' names.

use jarvis_protocol::{CoreToolName, ToolLabel};

use crate::messages;

/// The label of one of the core's tools, which no manifest declares; a test
/// holds one for each of `CoreToolName::ALL`. A new tool does not
/// compile until it has its label.
pub(crate) fn core_label(tool: CoreToolName) -> ToolLabel {
    let words = match tool {
        CoreToolName::UiShow => messages::tool_ui_show,
        CoreToolName::ListenPause => messages::tool_listen_pause,
        CoreToolName::TurnStop => messages::tool_turn_stop,
        CoreToolName::LoadSkill => messages::tool_load_skill,
        CoreToolName::SettingsGet => messages::tool_settings_get,
        CoreToolName::SettingsSet => messages::tool_settings_set,
        CoreToolName::MemoryRemember => messages::tool_memory_remember,
        CoreToolName::PluginsList => messages::tool_plugins_list,
        CoreToolName::PluginsEnable => messages::tool_plugins_enable,
        CoreToolName::ConnectionsFind => messages::tool_connections_find,
        CoreToolName::ConnectionsAdd => messages::tool_connections_add,
        CoreToolName::ConnectionsLink => messages::tool_connections_link,
        CoreToolName::ToolsLoad => messages::tool_tools_load,
    };
    messages::label(words)
}
