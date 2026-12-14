//! The tools the model is offered for a turn: the plugins' tools and the
//! core's own (spec §6.2).

use std::collections::HashMap;

use jarvis_protocol::{CORE_PLUGIN, CORE_TOOLS, PluginId, ToolSpec};

use super::super::ports::RegisteredTool;
use super::super::skills::{LOAD_SKILL, load_skill_schema};
use super::parts::Parts;
use crate::connections_tool;
use crate::memory_tool;
use crate::plugins_tool;
use crate::quiet_tool;
use crate::settings_tool;
use crate::ui_show;

/// A set of the core's tools offered only when something answers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CoreTool {
    Settings,
    Memory,
    Plugins,
    Connections,
    Skills,
}

/// The tools the model is offered for `parts`, and the owner of each name.
pub(super) fn offered_tools(
    parts: &Parts,
    registered: Vec<RegisteredTool>,
    with_skills: bool,
) -> (HashMap<String, PluginId>, Vec<ToolSpec>) {
    let offered: Vec<CoreTool> = [
        (CoreTool::Settings, parts.settings.is_bound()),
        (CoreTool::Memory, parts.memory_tool.is_bound()),
        (CoreTool::Plugins, parts.plugins_tool.offers_tool()),
        (CoreTool::Connections, parts.connections_tool.offers_tool()),
        (CoreTool::Skills, with_skills),
    ]
    .into_iter()
    .filter_map(|(tool, on)| on.then_some(tool))
    .collect();
    tool_specs(registered, &offered)
}

/// The tools the model is offered for a turn, and the owner of each name:
/// the plugins' tools first (a name already taken, a core tool's included,
/// is refused and logged), then `ui.show`, `listen.pause` and `turn.stop`,
/// then those of `offered`: the
/// settings' tools, `memory.remember`, `plugins.list` and `plugins.enable`,
/// `connections.add`, `load_skill`.
pub(super) fn tool_specs(
    registered: Vec<RegisteredTool>,
    offered: &[CoreTool],
) -> (HashMap<String, PluginId>, Vec<ToolSpec>) {
    let mut owners: HashMap<String, PluginId> = HashMap::new();
    let mut specs: Vec<ToolSpec> = Vec::new();
    for tool in registered {
        // A core tool's name stays the core's.
        if CORE_TOOLS.contains(&tool.spec.name.as_str()) || owners.contains_key(&tool.spec.name) {
            tracing::warn!(tool = %tool.spec.name, plugin = %tool.plugin_id.as_str(), "tool name already taken");
            continue;
        }
        owners.insert(tool.spec.name.clone(), tool.plugin_id);
        specs.push(tool.spec);
    }
    let mut core = vec![ui_show::spec()];
    core.extend(quiet_tool::specs());
    for tool in offered {
        match tool {
            CoreTool::Settings => core.extend(settings_tool::specs()),
            CoreTool::Memory => core.push(memory_tool::spec()),
            CoreTool::Plugins => core.extend([plugins_tool::list_spec(), plugins_tool::spec()]),
            CoreTool::Connections => core.push(connections_tool::spec()),
            CoreTool::Skills => core.push(ToolSpec {
                name: LOAD_SKILL.to_owned(),
                description: "Read a skill: instructions for a kind of task.".to_owned(),
                input_schema: load_skill_schema(),
            }),
        }
    }
    for spec in core {
        owners.insert(spec.name.clone(), PluginId::new(CORE_PLUGIN));
        specs.push(spec);
    }
    (owners, specs)
}
