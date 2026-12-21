//! The tools the model is offered for a turn: the plugins' tools and the
//! core's own (spec §6.2).

use std::collections::HashMap;

use jarvis_protocol::{
    CORE_PLUGIN, CORE_TOOLS, ChatRequest, MemoryItem, PluginId, Thinking, ToolSpec, TurnContext,
};
use tokio_util::sync::CancellationToken;

use super::super::ports::RegisteredTool;
use super::super::prompt::{self, PromptBudget, tool_tokens};
use super::super::skills::{LOAD_SKILL, load_skill_schema};
use super::deferred::Deferred;
use super::parts::Parts;
use super::stop::{Stop, race};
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

/// The request, tool owners and context budget built once at the start of a
/// turn.
pub(super) struct PreparedTurn {
    pub(super) owners: HashMap<String, PluginId>,
    pub(super) deferred: Deferred,
    pub(super) budget: PromptBudget,
    pub(super) with_tools: PromptBudget,
    pub(super) history_turns: Vec<usize>,
    pub(super) request: ChatRequest,
}

/// Builds the turn's offered tool definitions, owner map and deferred
/// connection index within `budget`.
fn build_tools(
    parts: &Parts,
    registered: Vec<RegisteredTool>,
    has_skills: bool,
    ctx_size: u32,
    budget: PromptBudget,
) -> (HashMap<String, PluginId>, Deferred, Vec<ToolSpec>) {
    let (mut owners, specs) = offered_tools(parts, registered, has_skills);
    // The connections' tools past a tenth of the context wait for
    // `tools.load`; the owners keep them, so a call to one is read.
    let (specs, deferred) = Deferred::split(&mut owners, specs, ctx_size);
    let specs = fit_tools(&mut owners, specs, budget.tools_share());
    (owners, deferred, specs)
}

/// Builds the turn's initial request, tools and budget.
pub(super) async fn prepare(
    parts: &Parts,
    context: &TurnContext,
    cancel: &CancellationToken,
) -> Result<PreparedTurn, Stop> {
    let skills = parts.skills.read().list();
    let (registered, memories) = listed_and_recalled(parts, context, cancel).await?;
    // Each is named in the prompt, for `plugins.enable` to turn it on.
    let off = parts.plugins_tool.off();
    // Named in the prompt, so the model never claims one the user lacks.
    let connections = parts.connections_tool.known();
    let budget = PromptBudget::of_ctx_size(context.profile.ctx_size);
    let (owners, deferred, specs) = build_tools(
        parts,
        registered,
        !skills.is_empty(),
        context.profile.ctx_size,
        budget,
    );
    let prompt::Conversation {
        messages,
        history_turns,
    } = prompt::conversation(context, &skills, &off, &memories, &connections)
        .map_err(Stop::Failed)?;
    let request = ChatRequest {
        model: context.profile.name.as_str().to_owned(),
        messages,
        tools: specs,
        thinking: Thinking::from_setting(context.thinking),
    };
    let with_tools = budget.less_tools(&request.tools);
    Ok(PreparedTurn {
        owners,
        deferred,
        budget,
        with_tools,
        history_turns,
        request,
    })
}

/// The refreshed tools, owners and budget after `plugins.enable` registers a
/// newly enabled plugin mid-turn (JAR-415).
pub(super) struct RefreshedTools {
    pub(super) owners: HashMap<String, PluginId>,
    pub(super) deferred: Deferred,
    pub(super) specs: Vec<ToolSpec>,
    pub(super) with_tools: PromptBudget,
}

/// Re-reads the registered tools mid-turn and keeps any deferred connection
/// tools already loaded earlier in the turn.
pub(super) async fn refresh_tools(
    parts: &Parts,
    context: &TurnContext,
    budget: PromptBudget,
    previous: &Deferred,
    cancel: &CancellationToken,
) -> Result<RefreshedTools, Stop> {
    let has_skills = !parts.skills.read().list().is_empty();
    let registered = race(cancel, parts.tools.tools()).await?;
    let (owners, deferred, mut specs) = build_tools(
        parts,
        registered,
        has_skills,
        context.profile.ctx_size,
        budget,
    );
    deferred.restore_sent(previous, &mut specs, budget.tools_share());
    let with_tools = budget.less_tools(&specs);
    Ok(RefreshedTools {
        owners,
        deferred,
        specs,
        with_tools,
    })
}

/// The tools the plugins offer and the memories the request recalls,
/// read together: they do not depend on each other.
async fn listed_and_recalled(
    parts: &Parts,
    context: &TurnContext,
    cancel: &CancellationToken,
) -> Result<(Vec<RegisteredTool>, Vec<MemoryItem>), Stop> {
    let recall = async {
        match &parts.memory {
            Some(memory) => memory.recall(prompt::input_text(&context.turn.input)).await,
            None => Vec::new(),
        }
    };
    race(cancel, async { tokio::join!(parts.tools.tools(), recall) }).await
}
