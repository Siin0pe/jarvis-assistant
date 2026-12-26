//! The tools the model is offered for a turn: the plugins' tools and the
//! core's own (spec §6.2).

use std::collections::HashMap;

use jarvis_protocol::{
    CORE_PLUGIN, CORE_TOOLS, ChatMessage, ChatRequest, MemoryItem, PluginId, Thinking, ToolSpec,
    TurnContext,
};
use tokio_util::sync::CancellationToken;

use super::super::calculation::asks_calculation;
use super::super::calls::CallReader;
use super::super::live::asks_live_figure;
use super::super::pending;
use super::super::ports::RegisteredTool;
use super::super::prompt::{self, PromptBudget};
use super::super::skills::{LOAD_SKILL, load_skill_schema};
use super::deferred::Deferred;
use super::long_file::Reading;
use super::opened_earlier::remind;
use super::parts::Parts;
use super::retry::Retry;
use super::stop::{Stop, race};
use crate::account_tool;
use crate::connections_tool;
use crate::mail_plugin;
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
    Accounts,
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
        (
            CoreTool::Accounts,
            !mail_plugin::proposable(
                parts.connections_tool.linkable(),
                registered
                    .iter()
                    .any(|tool| mail_plugin::is_plugin(&tool.plugin_id)),
            )
            .is_empty(),
        ),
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
/// `connections.add`, `connections.link`, `load_skill`.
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
            CoreTool::Accounts => core.push(account_tool::spec()),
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

/// The request, the reader of its calls and the context budget, built once at
/// the start of a turn.
pub(super) struct PreparedTurn<'a> {
    pub(super) reader: CallReader<'a>,
    pub(super) deferred: Deferred,
    pub(super) budget: PromptBudget,
    pub(super) with_tools: PromptBudget,
    pub(super) history_turns: Vec<usize>,
    pub(super) request: ChatRequest,
    pub(super) retry: Retry,
    pub(super) reading: Reading,
    /// What the request recalled, kept for the prompt written again mid-turn.
    pub(super) memories: Vec<MemoryItem>,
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
pub(super) async fn prepare<'a>(
    parts: &Parts,
    context: &'a TurnContext,
    cancel: &CancellationToken,
) -> Result<PreparedTurn<'a>, Stop> {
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
    let linkable = mail_plugin::proposable(
        parts.connections_tool.linkable(),
        mail_plugin::serves(&owners),
    );
    let prompt::Conversation {
        mut messages,
        history_turns,
    } = prompt::conversation(context, &skills, &off, &memories, &connections, &linkable)
        .map_err(Stop::Failed)?;
    let input = prompt::input_text(&context.turn.input);
    let pending = pending::read(&context.history, input, &owners);
    // Reading a course again would end the wait for the answer to its quiz.
    if pending.is_none() {
        remind(&*parts.gate, context, &mut messages).map_err(Stop::Failed)?;
    }
    let mut request = ChatRequest {
        model: context.profile.name.as_str().to_owned(),
        messages,
        tools: specs,
        thinking: Thinking::from_setting(context.thinking),
    };
    // A figure to check comes first, then an answer awaited.
    let retry = if owes_live_figure(parts, input, &owners, &request.tools) {
        Retry::checking()
    } else if let Some(pending) = pending {
        Retry::awaiting(pending)
    } else if asks_calculation(input) && !request.tools.is_empty() {
        Retry::counting()
    } else {
        Retry::default()
    };
    request.thinking = retry.first_thinking(request.thinking);
    let with_tools = budget.less_tools(&request.tools);
    Ok(PreparedTurn {
        reader: CallReader::new(owners, &context.turn.id),
        deferred,
        budget,
        with_tools,
        history_turns,
        request,
        retry,
        reading: Reading::new(context),
        memories,
    })
}

/// Whether `request` asks for a figure that changes while one of the tools
/// offered gives some. Without one, the model says it has no such tool.
fn owes_live_figure(
    parts: &Parts,
    request: &str,
    owners: &HashMap<String, PluginId>,
    offered: &[ToolSpec],
) -> bool {
    let gives_live_data = |tool: &ToolSpec| {
        owners
            .get(&tool.name)
            .is_some_and(|plugin| parts.gate.live_data(plugin, &tool.name))
    };
    asks_live_figure(request) && offered.iter().any(gives_live_data)
}

/// The refreshed tool owners and budget after `plugins.enable` turned a
/// plugin on (JAR-415) or `connections.link` linked an account (ADR-0134)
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
    memories: &[MemoryItem],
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
    refreshed.restore_sent(deferred, &mut specs, budget.tools_share());
    *deferred = refreshed;
    let with_tools = budget.less_tools(&specs);
    let system = prompt::system_prompt(
        context,
        &skills,
        &parts.plugins_tool.off(),
        memories,
        &parts.connections_tool.known(),
        &mail_plugin::proposable(
            parts.connections_tool.linkable(),
            mail_plugin::serves(&owners),
        ),
    )
    .map_err(Stop::Failed)?;
    if let Some(first) = request.messages.first_mut() {
        *first = ChatMessage::System(system);
    }
    request.tools = specs;
    Ok(RefreshedTools { owners, with_tools })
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
