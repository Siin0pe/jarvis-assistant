//! The tools the request only names (ADR-0236): the connections' past a tenth
//! of the context, then the largest plugins' while the definitions pass the
//! tools' share. They are left out of the request, and the core tool `tools.load`, whose description is their index (each tool's
//! name and the first sentence of its description), gives the model the
//! definitions it asks for, for the rest of the turn.

use std::collections::{HashMap, HashSet};

use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, CORE_PLUGIN, ChatMessage, CoreToolName, PluginId, ToolCall,
    ToolResult, ToolSpec,
};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::calls::{error_result, text_result};
use super::super::prompt::{estimated_tokens, tool_tokens};

/// Name of the core tool that loads deferred tools.
pub(crate) const TOOLS_LOAD: &str = CoreToolName::ToolsLoad.as_str();

/// The part of the context, in tenths, the connections' definitions may take
/// before they are deferred, and the index of them may take (proposed): a
/// tenth, the share past which Claude Code defers its MCP tools.
const DEFER_TENTHS: usize = 1;

/// The longest line of a tool's description the index keeps, in bytes.
const INDEX_LINE: usize = 80;

/// The tools of the turn left out of the request, the ones the model asked
/// for since the loop last added them, and the ones already in the request.
#[derive(Debug, Default)]
pub(super) struct Deferred {
    /// In the order the index lists them.
    specs: Vec<ToolSpec>,
    /// The estimated tokens kept for loaded tools past the tools' share:
    /// the plugins' tools fill that share alone, and nothing would load.
    reserve: usize,
    /// What the model asked and the room it takes, kept from one step's
    /// `tools.load` to the loop adding them; never held across a wait.
    loads: Mutex<Loads>,
}

/// The tools asked and sent, and the room left for more.
#[derive(Debug, Default)]
struct Loads {
    /// Asked since the loop last added them, in the order asked.
    asked: Vec<String>,
    /// In the request already.
    sent: Vec<String>,
    /// Those of `sent` the search gave and the model has not used, the closest
    /// to the request first: they leave their place to a tool it asks.
    given: Vec<String>,
    /// Those that left since the loop last added tools.
    left: Vec<String>,
    /// The estimated tokens the tools' definitions may still take.
    room: usize,
}

impl Deferred {
    /// Splits the offered `specs`: the tools of the owners [`waiting`] names
    /// leave the request for the turn's [`Deferred`], and `tools.load`, their
    /// index in its description, joins it, owned by the core in `owners`.
    /// The core's tools always stay.
    pub(super) fn split(
        owners: &mut HashMap<String, PluginId>,
        specs: Vec<ToolSpec>,
        ctx_size: u32,
        tools_share: usize,
    ) -> (Vec<ToolSpec>, Self) {
        let tenth = share(ctx_size);
        let waiting = waiting(owners, &specs, tenth, tools_share);
        if waiting.is_empty() {
            return (specs, Self::default());
        }
        let (deferred, mut kept): (Vec<ToolSpec>, Vec<ToolSpec>) =
            specs.into_iter().partition(|spec| {
                owners
                    .get(&spec.name)
                    .is_some_and(|owner| waiting.contains(owner))
            });
        kept.push(load_spec(&deferred, tenth));
        owners.insert(TOOLS_LOAD.to_owned(), PluginId::new(CORE_PLUGIN));
        let deferred = Self {
            specs: deferred,
            reserve: tenth,
            ..Self::default()
        };
        (kept, deferred)
    }

    /// Sets the room the tools' definitions may still take: `share` and the
    /// reserve, less the tools of the request.
    pub(super) fn set_room(&self, share: usize, tools: &[ToolSpec]) {
        let taken: usize = tools.iter().map(tool_tokens).sum();
        self.loads.lock().room = (share + self.reserve).saturating_sub(taken);
    }

    /// Runs `tools.load`: asks the deferred tools the call names that fit
    /// the room left, for the loop to add after this step, and says which
    /// are loaded, which do not fit and which are no deferred tool.
    pub(super) fn load(&self, call: &ToolCall) -> ToolResult {
        let args: LoadArgs = match LoadArgs::deserialize(&call.arguments) {
            Ok(args) => args,
            Err(err) => return error_result(&call.id, format!("invalid arguments: {err}")),
        };
        let (mut loaded, mut full, mut unknown) = (Vec::new(), Vec::new(), Vec::new());
        for name in args.tools {
            match self.ask(&name) {
                Asked::Loaded => loaded.push(name),
                Asked::NoRoom => full.push(name),
                Asked::Unknown => unknown.push(name),
            }
        }
        if loaded.is_empty() {
            let mut reasons = Vec::new();
            if !full.is_empty() {
                reasons.push(format!(
                    "no room left in the context for {}",
                    full.join(", ")
                ));
            }
            if !unknown.is_empty() {
                reasons.push(format!("no such tool to load: {}", unknown.join(", ")));
            }
            return error_result(&call.id, reasons.join("; "));
        }
        let mut text = format!("Loaded: {}.", loaded.join(", "));
        if !full.is_empty() {
            text.push_str(" No room left for: ");
            text.push_str(&full.join(", "));
            text.push('.');
        }
        if !unknown.is_empty() {
            text.push_str(" No such tool: ");
            text.push_str(&unknown.join(", "));
            text.push('.');
        }
        text_result(&call.id, text)
    }

    /// Asks `name` to load, when it is deferred, not sent, and fits the room,
    /// which the tools given and not used leave if it must.
    fn ask(&self, name: &str) -> Asked {
        let Some(spec) = self.specs.iter().find(|spec| spec.name == name) else {
            return Asked::Unknown;
        };
        let mut loads = self.loads.lock();
        loads.given.retain(|given| given != name);
        if loads
            .sent
            .iter()
            .chain(&loads.asked)
            .any(|taken| taken == name)
        {
            return Asked::Loaded;
        }
        let tokens = tool_tokens(spec);
        if !self.make_room(&mut loads, tokens) {
            return Asked::NoRoom;
        }
        loads.room -= tokens;
        // A copy: the caller lists the name it asked too.
        loads.asked.push(name.to_owned());
        Asked::Loaded
    }

    /// Whether `tokens` fit the room, once the tools given and not used have
    /// left as needed, the farthest from the request first. None leaves when
    /// all of them would not be enough.
    fn make_room(&self, loads: &mut Loads, tokens: usize) -> bool {
        let size = |name: &String| {
            let spec = self.specs.iter().find(|spec| spec.name == *name);
            spec.map_or(0, tool_tokens)
        };
        if tokens > loads.room + loads.given.iter().map(size).sum::<usize>() {
            return false;
        }
        while tokens > loads.room {
            let Some(name) = loads.given.pop() else {
                return false;
            };
            loads.room += size(&name);
            loads.sent.retain(|sent| *sent != name);
            loads.left.push(name);
        }
        true
    }

    /// The tools that wait.
    pub(super) fn waiting(&self) -> &[ToolSpec] {
        &self.specs
    }

    /// Adds to `tools` those of `names` that wait, in their order, while
    /// they fit the room. One too large leaves its place to the next.
    pub(super) fn preload(&self, names: &[String], tools: &mut Vec<ToolSpec>) {
        for name in names {
            self.ask(name);
        }
        let given = self.loads.lock().asked.clone();
        if self.add_asked(tools) {
            tracing::info!(tools = ?given, "tools close to the request given");
            self.loads.lock().given = given;
        }
    }

    /// Splits the calls of one answer: those that may go to the gate, and,
    /// for each call of a deferred tool not in the request yet, its result:
    /// the tool is asked to load, and the model to call it again once its
    /// definition is in. The last value holds the ids of those that will load:
    /// the others held cannot.
    pub(super) fn hold(
        &self,
        calls: Vec<(String, ToolCall)>,
    ) -> (Vec<(String, ToolCall)>, Vec<ChatMessage>, Vec<String>) {
        if self.specs.is_empty() {
            return (calls, Vec::new(), Vec::new());
        }
        // Used from now on, before another call of the answer takes their place.
        self.loads
            .lock()
            .given
            .retain(|given| calls.iter().all(|(_, call)| call.tool != *given));
        let mut held = Vec::new();
        let mut loading = Vec::new();
        let mut run = Vec::with_capacity(calls.len());
        for (model_id, call) in calls {
            let waiting = self.specs.iter().any(|spec| spec.name == call.tool)
                && !self.loads.lock().sent.contains(&call.tool);
            if !waiting {
                run.push((model_id, call));
                continue;
            }
            let text = match self.ask(&call.tool) {
                Asked::Loaded => {
                    loading.push(model_id.clone());
                    format!(
                        "Not run: {} is not loaded. Its definition comes with the next request.",
                        call.tool
                    )
                }
                Asked::NoRoom | Asked::Unknown => {
                    format!(
                        "Not run: {} is not loaded, and the context has no room left for it.",
                        call.tool
                    )
                }
            };
            held.push(ChatMessage::Tool {
                call_id: model_id,
                text,
            });
        }
        (run, held, loading)
    }

    /// Adds the tools asked since the last step to `tools`, marked sent, in
    /// place of those that left for them; whether any is added.
    pub(super) fn add_asked(&self, tools: &mut Vec<ToolSpec>) -> bool {
        let mut loads = self.loads.lock();
        let asked = std::mem::take(&mut loads.asked);
        let left = std::mem::take(&mut loads.left);
        tools.retain(|tool| !left.contains(&tool.name));
        let before = tools.len();
        for name in asked {
            if let Some(spec) = self.specs.iter().find(|spec| spec.name == name) {
                tools.push(spec.clone());
                loads.sent.push(name);
            }
        }
        tools.len() > before
    }

    /// Re-adds deferred tools that were already sent or asked in `previous`
    /// before the turn's tools were refreshed (e.g. after `plugins.enable`),
    /// within the room. Those the search gave and the model has not used are
    /// left to the next search.
    pub(super) fn restore_sent(&self, previous: &Self, tools: &mut Vec<ToolSpec>) {
        let to_restore: Vec<String> = {
            let loads = previous.loads.lock();
            let chosen = loads.sent.iter().filter(|sent| !loads.given.contains(sent));
            chosen.chain(&loads.asked).cloned().collect()
        };
        if to_restore.is_empty() || self.specs.is_empty() {
            return;
        }
        for name in to_restore {
            if self.ask(&name) == Asked::NoRoom {
                break;
            }
        }
        self.add_asked(tools);
    }
}

/// The estimated tokens of an owner's tools: their definitions, and their
/// lines in the index.
#[derive(Debug, Clone, Copy, Default)]
struct Size {
    whole: usize,
    index: usize,
}

/// The owners whose tools wait for `tools.load`: every connection when
/// together they take more than `tenth` estimated tokens, then the owner with
/// the largest definitions, one after the other, while what stays passes
/// `tools_share`. Left out instead, a plugin the user sees as active could
/// never be used, and nothing said so.
fn waiting(
    owners: &HashMap<String, PluginId>,
    specs: &[ToolSpec],
    tenth: usize,
    tools_share: usize,
) -> HashSet<PluginId> {
    let mut taken = 0_usize;
    let mut sizes: HashMap<&PluginId, Size> = HashMap::new();
    for spec in specs {
        let tokens = tool_tokens(spec);
        taken = taken.saturating_add(tokens);
        // A tool with no owner is the core's.
        if let Some(owner) = owners
            .get(&spec.name)
            .filter(|owner| owner.as_str() != CORE_PLUGIN)
        {
            let size = sizes.entry(owner).or_default();
            size.whole += tokens;
            size.index += estimated_tokens(&index_line(spec));
        }
    }
    // Largest first, then by id: the same owners from one turn to the next.
    let mut largest: Vec<(&PluginId, Size)> = sizes.into_iter().collect();
    largest
        .sort_by(|(a, a_size), (b, b_size)| b_size.whole.cmp(&a_size.whole).then_with(|| a.cmp(b)));
    let (connections, plugins): (Vec<_>, Vec<_>) = largest
        .iter()
        .partition(|(owner, _)| owner.as_str().starts_with(CONNECTION_OWNER_PREFIX));
    let together: usize = connections.iter().map(|(_, size)| size.whole).sum();
    let (first, rest) = if together > tenth {
        (connections, plugins)
    } else {
        (Vec::new(), largest)
    };

    let mut left = taken;
    let mut waiting = HashSet::new();
    let mut index = tool_tokens(&load_spec(&[], tenth));
    let mut wait = |owner: &PluginId, size: Size| {
        taken -= size.whole;
        index += size.index;
        waiting.insert(owner.clone());
        taken.saturating_add(index.min(tenth))
    };
    for (owner, size) in first {
        left = wait(owner, size);
    }
    for (owner, size) in rest {
        if left <= tools_share {
            break;
        }
        left = wait(owner, size);
        tracing::info!(owner = %owner.as_str(), tokens = size.whole, "the tools wait for tools.load");
    }
    waiting
}

/// What asking one tool to load gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Asked, or in the request already.
    Loaded,
    /// Deferred, but its definition does not fit the room left.
    NoRoom,
    /// No deferred tool has that name.
    Unknown,
}

/// The arguments of `tools.load`, parsed strictly: the model's output is
/// untrusted (ADR-0239).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadArgs {
    tools: Vec<String>,
}

/// A tenth of the context, in estimated tokens, of 32k at most: a larger
/// context sends no more tools.
fn share(ctx_size: u32) -> usize {
    usize::try_from(ctx_size.min(jarvis_protocol::CATALOGUE_CONTEXT))
        .unwrap_or(usize::MAX)
        .saturating_mul(DEFER_TENTHS)
        / 10
}

/// `tools.load`, its description the index of `deferred`: each tool's name
/// and the first sentence of its description, or the names alone when it does
/// not fit `share`, then as many names as fit, the count of the others said.
fn load_spec(deferred: &[ToolSpec], share: usize) -> ToolSpec {
    const HEAD: &str = "Load tools before calling them, by their names: their definitions \
                        come with the result. The tools:\n";
    let lines: Vec<String> = deferred.iter().map(index_line).collect();
    let names: Vec<String> = deferred
        .iter()
        .map(|spec| format!("{}\n", spec.name))
        .collect();
    let fits = |lines: &[String]| {
        estimated_tokens(HEAD)
            + lines
                .iter()
                .map(|line| estimated_tokens(line))
                .sum::<usize>()
            <= share
    };
    let mut description = HEAD.to_owned();
    if fits(&lines) {
        description.extend(lines);
    } else if fits(&names) {
        description.extend(names);
    } else {
        let mut used = estimated_tokens(HEAD);
        let mut listed = 0;
        for name in &names {
            used += estimated_tokens(name);
            if used > share {
                break;
            }
            description.push_str(name);
            listed += 1;
        }
        description.push_str("and ");
        description.push_str(&(names.len() - listed).to_string());
        description.push_str(" more.\n");
    }
    ToolSpec {
        name: TOOLS_LOAD.to_owned(),
        description,
        input_schema: load_schema(),
    }
}

/// A tool's line in the index: its name, and the first sentence of its
/// description cut to [`INDEX_LINE`] bytes on a character.
fn index_line(spec: &ToolSpec) -> String {
    let first = spec
        .description
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let first = first
        .split_once(". ")
        .map_or(first, |(sentence, _)| sentence);
    let cut = &first[..first.floor_char_boundary(INDEX_LINE)];
    if cut.is_empty() {
        format!("{}\n", spec.name)
    } else {
        format!("{}: {}\n", spec.name, cut.trim_end_matches('.'))
    }
}

/// The JSON schema of `tools.load`, for the model.
fn load_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "tools": {
                "type": "array",
                "items": { "type": "string" },
                "description": "The names of the tools to load."
            }
        },
        "required": ["tools"]
    })
}

#[cfg(test)]
mod tests;
