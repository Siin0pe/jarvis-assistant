//! The core's own plugin (spec §5, principle 1): the id it lists in
//! `plugin.list` and the tools it gives the model itself. A leaf:
//! `plugin/validate.rs` refuses a manifest that claims the id, and the core
//! names the tools through the crate root.

/// Plugin id of the tools the core provides itself.
pub const CORE_PLUGIN: &str = "jarvis.core";

/// The tools the core gives the model, under [`CORE_PLUGIN`]: `ui.show` opens
/// a HUD view, `listen.pause` pauses listening and `turn.stop` stops the
/// answer when the user asks it in their own words, `load_skill` returns a skill's Markdown (spec §6.2),
/// `settings.get` and `settings.set` read and change Jarvis's own settings,
/// never the permissions, `memory.remember` keeps a lasting
/// preference the user states, `plugins.list` lists the plugins, their
/// state and their tools, `plugins.enable` turns a plugin on again, and
/// `connections.find` searches the catalogue and the MCP registry for a
/// service's server, `connections.add` adds a connection to an MCP server
/// online once the user confirms it on a card, `connections.link` links a
/// known account (for example a mailbox) the same way (ADR-0238), and
/// `tools.load` gives the definitions of a connection's tools the request
/// only names (ADR-0236).
/// Reminders are a plugin (`jarvis.reminders`), not the
/// core (spec §5, principle 1). The names are the ones the model and the
/// manifests use; each is written here once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreToolName {
    /// `ui.show`.
    UiShow,
    /// `listen.pause`.
    ListenPause,
    /// `turn.stop`.
    TurnStop,
    /// `load_skill`.
    LoadSkill,
    /// `settings.get`.
    SettingsGet,
    /// `settings.set`.
    SettingsSet,
    /// `memory.remember`.
    MemoryRemember,
    /// `plugins.list`.
    PluginsList,
    /// `plugins.enable`.
    PluginsEnable,
    /// `connections.find`.
    ConnectionsFind,
    /// `connections.add`.
    ConnectionsAdd,
    /// `connections.link`.
    ConnectionsLink,
    /// `tools.load`.
    ToolsLoad,
}

impl CoreToolName {
    /// Every core tool, in the order the model is offered them.
    pub const ALL: [Self; 13] = [
        Self::UiShow,
        Self::ListenPause,
        Self::TurnStop,
        Self::LoadSkill,
        Self::SettingsGet,
        Self::SettingsSet,
        Self::MemoryRemember,
        Self::PluginsList,
        Self::PluginsEnable,
        Self::ConnectionsFind,
        Self::ConnectionsAdd,
        Self::ConnectionsLink,
        Self::ToolsLoad,
    ];

    /// The tool's name, as the model calls it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UiShow => "ui.show",
            Self::ListenPause => "listen.pause",
            Self::TurnStop => "turn.stop",
            Self::LoadSkill => "load_skill",
            Self::SettingsGet => "settings.get",
            Self::SettingsSet => "settings.set",
            Self::MemoryRemember => "memory.remember",
            Self::PluginsList => "plugins.list",
            Self::PluginsEnable => "plugins.enable",
            Self::ConnectionsFind => "connections.find",
            Self::ConnectionsAdd => "connections.add",
            Self::ConnectionsLink => "connections.link",
            Self::ToolsLoad => "tools.load",
        }
    }

    /// The core tool a name gives, `None` for any other tool.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.as_str() == name)
    }
}

/// The names of [`CoreToolName::ALL`].
pub const CORE_TOOLS: [&str; 13] = {
    let mut names = [""; 13];
    let mut index = 0;
    while index < names.len() {
        names[index] = CoreToolName::ALL[index].as_str();
        index += 1;
    }
    names
};

#[cfg(test)]
mod tests {
    use super::{CORE_PLUGIN, CORE_TOOLS, CoreToolName};

    #[test]
    fn a_core_tool_name_is_read_back_and_no_other_is_a_core_tool() {
        for tool in CoreToolName::ALL {
            assert_eq!(CoreToolName::from_name(tool.as_str()), Some(tool));
        }
        assert_eq!(CoreToolName::from_name("settings.Get"), None);
        assert_eq!(CoreToolName::from_name("web.fetch"), None);
        assert_eq!(CORE_TOOLS.len(), CoreToolName::ALL.len());
    }

    #[test]
    fn the_core_plugin_and_its_tools_are_named() {
        assert_eq!(CORE_PLUGIN, "jarvis.core");
        assert_eq!(
            CORE_TOOLS,
            [
                "ui.show",
                "listen.pause",
                "turn.stop",
                "load_skill",
                "settings.get",
                "settings.set",
                "memory.remember",
                "plugins.list",
                "plugins.enable",
                "connections.find",
                "connections.add",
                "connections.link",
                "tools.load"
            ]
        );
    }
}
