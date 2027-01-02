//! The tools the model is offered for a turn: the plugins' tools and the
//! core's own (spec §6.2).

use std::collections::HashMap;

use jarvis_protocol::{
    CORE_PLUGIN, CORE_TOOLS, CatalogueId, ChatMessage, ChatRequest, MemoryItem, PluginId, Sampling,
    Thinking, ToolSpec, TurnContext,
};
use tokio_util::sync::CancellationToken;

use super::super::earlier_ids::ReplayedNames;
use super::super::ports::RegisteredTool;
use super::super::prompt::{self, PromptBudget};
use super::super::skills::{LOAD_SKILL, load_skill_schema};
use super::closest::DECISIVE;
use super::deferred::Deferred;
use super::long_file::Reading;
use super::parts::Parts;
use super::stop::{Stop, race};
use crate::account_tool;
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
    ConnectionsFind,
    Accounts,
    Skills,
}

/// The tools the model is offered for `parts`, and the owner of each name.
/// A plugin's or a connection's tool the user set to « Jamais » is left out:
/// the gate would refuse every call of it (ADR-0239).
pub(super) fn offered_tools(
    parts: &Parts,
    mut registered: Vec<RegisteredTool>,
    with_skills: bool,
) -> (HashMap<String, PluginId>, Vec<ToolSpec>) {
    registered.retain(|tool| !parts.gate.never(&tool.spec.name));
    let linkable = parts.connections_tool.linkable();
    let offered: Vec<CoreTool> = [
        (CoreTool::Settings, parts.settings.is_bound()),
        (CoreTool::Memory, parts.memory_tool.is_bound()),
        (CoreTool::Plugins, parts.plugins_tool.offers_tool()),
        (
            CoreTool::ConnectionsFind,
            parts.connections_tool.offers_find(),
        ),
        (CoreTool::Connections, parts.connections_tool.offers_tool()),
        (CoreTool::Accounts, !linkable.is_empty()),
        (CoreTool::Skills, with_skills),
    ]
    .into_iter()
    .filter_map(|(tool, on)| on.then_some(tool))
    .collect();
    let accounts: Vec<CatalogueId> = linkable.into_iter().map(|account| account.id).collect();
    tool_specs(registered, &offered, &accounts)
}

/// The tools the model is offered for a turn, and the owner of each name:
/// the plugins' tools first (a name already taken, a core tool's included,
/// is refused and logged), then `ui.show`, `listen.pause` and `turn.stop`,
/// then those of `offered`: the
/// settings' tools, `memory.remember`, `plugins.list` and `plugins.enable`,
/// `connections.find`, `connections.add`, `connections.link`, `load_skill`.
pub(super) fn tool_specs(
    registered: Vec<RegisteredTool>,
    offered: &[CoreTool],
    accounts: &[CatalogueId],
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
            CoreTool::ConnectionsFind => core.push(connections_tool::find_spec()),
            CoreTool::Connections => core.push(connections_tool::spec()),
            CoreTool::Accounts => core.push(account_tool::spec(accounts)),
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

/// The request, tool owners and context budget built once at the start of a
/// turn.
pub(super) struct PreparedTurn {
    pub(super) owners: HashMap<String, PluginId>,
    pub(super) deferred: Deferred,
    pub(super) budget: PromptBudget,
    pub(super) with_tools: PromptBudget,
    pub(super) history_turns: Vec<usize>,
    pub(super) earlier_names: ReplayedNames,
    pub(super) request: ChatRequest,
    pub(super) reading: Reading,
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
    // What does not fit waits for `tools.load`; the owners keep it, so a call
    // to one of these tools is read.
    let (specs, deferred) = Deferred::split(&mut owners, specs, ctx_size, budget.tools_share());
    (owners, deferred, specs)
}

/// Builds the turn's initial request, tools and budget.
pub(super) async fn prepare(
    parts: &Parts,
    context: &TurnContext,
    cancel: &CancellationToken,
) -> Result<PreparedTurn, Stop> {
    let skills = parts.skills.read().list();
    let (registered, memories) = listed_and_recalled(parts, cancel).await?;
    // Each is named in the prompt, for `plugins.enable` to turn it on.
    let off = parts.plugins_tool.off();
    // Named in the prompt, so the model never claims one the user lacks.
    let connections = parts.connections_tool.known();
    let budget = PromptBudget::of_ctx_size(context.profile.ctx_size);
    let (owners, deferred, mut specs) = build_tools(
        parts,
        registered,
        !skills.is_empty(),
        context.profile.ctx_size,
        budget,
    );
    deferred.set_room(budget.tools_share(), &specs);
    give_closest(parts, context, &deferred, &mut specs, cancel).await?;
    let linkable = parts.connections_tool.linkable();
    let call_names = parts.call_names.lock().for_history(&context.history);
    let (
        prompt::Conversation {
            messages,
            history_turns,
        },
        earlier_names,
    ) = prompt::conversation(
        context,
        &skills,
        &off,
        &memories,
        &connections,
        &linkable,
        &call_names,
    )
    .map_err(Stop::Failed)?;
    let request = ChatRequest {
        model: context.profile.name.as_str().to_owned(),
        messages,
        tools: specs,
        thinking: Thinking::from_setting(context.thinking),
        sampling: Sampling::Server,
    };
    let with_tools = budget.less_tools(&request.tools);
    Ok(PreparedTurn {
        owners,
        deferred,
        budget,
        with_tools,
        history_turns,
        earlier_names,
        request,
        reading: Reading::new(context),
    })
}

/// Adds to `specs` the waiting tools close to the request, when one of the
/// closest waits. The request reads
/// the same way all along the turn, so a refresh finds the same tools.
async fn give_closest(
    parts: &Parts,
    context: &TurnContext,
    deferred: &Deferred,
    specs: &mut Vec<ToolSpec>,
    cancel: &CancellationToken,
) -> Result<(), Stop> {
    let Some(closest) = &parts.closest else {
        return Ok(());
    };
    if !context.tool_search || deferred.waiting().is_empty() {
        return Ok(());
    }
    let names: Vec<String> = {
        // Those already given take places too: a request they answer needs
        // no other.
        let mut offered: Vec<&ToolSpec> = specs.iter().collect();
        offered.extend(
            deferred
                .waiting()
                .iter()
                .filter(|waiting| specs.iter().all(|spec| spec.name != waiting.name)),
        );
        let previous = context.history.last().map(|turn| turn.input.text());
        let found = closest.of(&offered, context.turn.input.text(), previous);
        let found = race(cancel, found).await?;
        let given = |name: &&str| specs.iter().any(|spec| spec.name == **name);
        if found.iter().take(DECISIVE).all(given) {
            return Ok(());
        }
        found.into_iter().map(str::to_owned).collect()
    };
    deferred.preload(&names, specs);
    Ok(())
}

/// The refreshed tool owners and budget after `plugins.enable` turned a
/// plugin on (JAR-415) or `connections.link` linked an account (ADR-0238)
/// mid-turn.
pub(super) struct RefreshedTools {
    pub(super) owners: HashMap<String, PluginId>,
    pub(super) with_tools: PromptBudget,
}

/// Re-reads the registered tools mid-turn and keeps any deferred connection
/// tools already loaded earlier in the turn. `deferred` and `request` get
/// them, and the system prompt of `request` is written again: it names what
/// is off or not connected, which just changed.
pub(super) async fn refresh_tools(
    parts: &Parts,
    context: &TurnContext,
    budget: PromptBudget,
    deferred: &mut Deferred,
    request: &mut ChatRequest,
    cancel: &CancellationToken,
) -> Result<RefreshedTools, Stop> {
    let skills = parts.skills.read().list();
    let registered = race(cancel, parts.tools.tools()).await?;
    let (mut owners, refreshed, mut specs) = build_tools(
        parts,
        registered,
        !skills.is_empty(),
        context.profile.ctx_size,
        budget,
    );
    // Still read once the last account is linked and the tool is not offered:
    // a second call is told so (`account_tool::split_linked`), not malformed.
    owners.insert(
        account_tool::CONNECTIONS_LINK.to_owned(),
        PluginId::new(CORE_PLUGIN),
    );
    refreshed.set_room(budget.tools_share(), &specs);
    refreshed.restore_sent(deferred, &mut specs);
    // An account just linked brings the tools the request was waiting for.
    give_closest(parts, context, &refreshed, &mut specs, cancel).await?;
    *deferred = refreshed;
    let with_tools = budget.less_tools(&specs);
    let system = prompt::system_prompt(
        context,
        &skills,
        &parts.plugins_tool.off(),
        &parts.connections_tool.known(),
        &parts.connections_tool.linkable(),
    );
    if let Some(first) = request.messages.first_mut() {
        *first = ChatMessage::System(system);
    }
    request.tools = specs;
    Ok(RefreshedTools { owners, with_tools })
}

/// The tools the plugins offer and the memories recalled (preferences and
/// procedures), read together: they do not depend on each other.
async fn listed_and_recalled(
    parts: &Parts,
    cancel: &CancellationToken,
) -> Result<(Vec<RegisteredTool>, Vec<MemoryItem>), Stop> {
    let recall = async {
        match &parts.memory {
            Some(memory) => memory.recall().await,
            None => Vec::new(),
        }
    };
    race(cancel, async { tokio::join!(parts.tools.tools(), recall) }).await
}
