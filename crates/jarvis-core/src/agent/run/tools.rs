//! The tools the model is offered for a turn: the plugins' tools and the
//! core's own (spec §6.2).

use std::collections::HashMap;

use jarvis_protocol::{CORE_PLUGIN, CORE_TOOLS, PluginId, ToolSpec};

use super::super::ports::RegisteredTool;
use super::super::prompt::tool_tokens;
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
/// A plugin's or a connection's tool the user set to « Jamais » is left out:
/// the gate would refuse every call of it (ADR-0084).
pub(super) fn offered_tools(
    parts: &Parts,
    mut registered: Vec<RegisteredTool>,
    with_skills: bool,
) -> (HashMap<String, PluginId>, Vec<ToolSpec>) {
    registered.retain(|tool| !parts.gate.never(&tool.spec.name));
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

/// Keeps the tools whose definitions fit `share` estimated tokens: the core's
/// always, then each other owner's tools whole, the owner with the smallest
/// definitions first, so that one connection with many tools never pushes out
/// the plugins' tools nor the core's. An owner left out loses its names in
/// `owners`, so a call to one of its tools is read as unknown; the log says
/// which owner and how many tools.
pub(super) fn fit_tools(
    owners: &mut HashMap<String, PluginId>,
    specs: Vec<ToolSpec>,
    share: usize,
) -> Vec<ToolSpec> {
    let core = PluginId::new(CORE_PLUGIN);
    let owner_of = |spec: &ToolSpec| {
        owners
            .get(&spec.name)
            .cloned()
            .unwrap_or_else(|| core.clone())
    };
    let mut taken = 0_usize;
    // Each other owner's tokens and number of tools.
    let mut others: HashMap<PluginId, (usize, usize)> = HashMap::new();
    for spec in &specs {
        let tokens = tool_tokens(spec);
        let owner = owner_of(spec);
        if owner == core {
            taken = taken.saturating_add(tokens);
        } else {
            let entry = others.entry(owner).or_default();
            entry.0 = entry.0.saturating_add(tokens);
            entry.1 += 1;
        }
    }
    // Smallest first, then by id: the same tools from one turn to the next.
    let mut by_size: Vec<(PluginId, (usize, usize))> = others.into_iter().collect();
    by_size.sort_by(|(a, (a_tokens, _)), (b, (b_tokens, _))| {
        a_tokens.cmp(b_tokens).then_with(|| a.cmp(b))
    });
    let mut left_out: Vec<PluginId> = Vec::new();
    for (owner, (tokens, tools)) in by_size {
        if taken.saturating_add(tokens) <= share {
            taken += tokens;
        } else {
            tracing::warn!(
                owner = %owner.as_str(),
                tools,
                tokens,
                "the tools are left out of the request: their definitions do not fit the context"
            );
            left_out.push(owner);
        }
    }
    if left_out.is_empty() {
        return specs;
    }
    let kept: Vec<ToolSpec> = specs
        .into_iter()
        .filter(|spec| !left_out.contains(&owner_of(spec)))
        .collect();
    owners.retain(|_, owner| !left_out.contains(owner));
    kept
}
