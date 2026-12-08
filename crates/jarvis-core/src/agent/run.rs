//! One turn of the agent loop (spec §6.2): ask the model, run the tool calls
//! it asks for, give it the results, until it answers.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    CORE_PLUGIN, CORE_TOOLS, ChatEvent, ChatFinish, ChatMessage, ChatModel, ChatRequest,
    EngineEvent, FinishReason, Lang, PluginId, TokenUsage, ToolCall, ToolContent, ToolResult,
    ToolSpec, TurnContext, TurnId, TurnStatus,
};
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::calls::{CallReader, error_result, result_text, text_result};
use super::ports::{PlanGate, RegisteredTool, Reviewed, ToolExecutor, Verdict};
use super::prompt;
use super::skills::{self, LOAD_SKILL, Skills, load_skill_schema};
use crate::memory::Memory;
use crate::settings_tool::{self, SettingsLink};
use crate::ui_show::{self, UI_SHOW};

/// Tool steps per turn before the model must wrap up (spec §6.2).
pub(crate) const MAX_STEPS: usize = 12;

/// Longest wait for one tool call (spec §6.2).
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(30);

/// What a turn needs.
#[derive(Clone)]
pub(crate) struct Parts {
    pub(crate) model: Arc<dyn ChatModel>,
    pub(crate) tools: Arc<dyn ToolExecutor>,
    pub(crate) gate: Arc<dyn PlanGate>,
    pub(crate) skills: Arc<RwLock<Skills>>,
    /// Recalls what earlier conversations asked (EF-29); `None` without a
    /// memory.
    pub(crate) memory: Option<Arc<Memory>>,
    /// What answers `settings.get` and `settings.set` (JAR-192); the tools
    /// are not offered until it is bound.
    pub(crate) settings: SettingsLink,
}

/// Why a turn stopped before its answer.
enum Stop {
    /// Cancelled: barge-in, « stop », a new request.
    Interrupted,
    /// Something failed; the message goes to `turn.ended`.
    Failed(String),
}

/// Runs the turn and sends its events, always ending with
/// [`EngineEvent::Done`] and nothing after.
pub(crate) async fn run(
    parts: Parts,
    context: TurnContext,
    cancel: CancellationToken,
    events: mpsc::Sender<EngineEvent>,
) {
    let mut usage = None;
    let done = match turn(&parts, &context, &cancel, &events, &mut usage).await {
        Ok(()) => EngineEvent::Done {
            status: TurnStatus::Done,
            error: None,
            usage,
        },
        Err(Stop::Interrupted) => EngineEvent::Done {
            status: TurnStatus::Interrupted,
            error: None,
            usage,
        },
        Err(Stop::Failed(error)) => EngineEvent::Done {
            status: TurnStatus::Failed,
            error: Some(error),
            usage,
        },
    };
    // Waited for, not raced with the cancel: the orchestrator reads a turn
    // until its `Done`, or drops the stream, which ends this send.
    if events.send(done).await.is_err() {
        tracing::debug!("the turn ended after its stream was dropped");
    }
}

/// Sends an event to the turn's stream, waiting while it is full
/// (backpressure), unless the turn is cancelled first.
///
/// # Errors
///
/// [`Stop::Interrupted`] when the turn is cancelled, or the stream was
/// dropped: nobody reads the turn any more, so it stops as on a cancel,
/// without asking the model or running a tool for nobody.
async fn emit(
    events: &mpsc::Sender<EngineEvent>,
    cancel: &CancellationToken,
    event: EngineEvent,
) -> Result<(), Stop> {
    // `Sender::send` is cancel safe: a lost race sends nothing.
    race(cancel, events.send(event))
        .await?
        .map_err(|_dropped| Stop::Interrupted)
}

async fn turn(
    parts: &Parts,
    context: &TurnContext,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    usage: &mut Option<TokenUsage>,
) -> Result<(), Stop> {
    let skills = parts.skills.read().list();
    // Independent: the memory is recalled while the tools are listed.
    let recall = async {
        match &parts.memory {
            Some(memory) => memory.recall(prompt::input_text(&context.turn.input)).await,
            None => Vec::new(),
        }
    };
    let (registered, memories) =
        race(cancel, async { tokio::join!(parts.tools.tools(), recall) }).await?;

    let (owners, specs) = tool_specs(registered, !skills.is_empty(), parts.settings.is_bound());

    // One request for the whole turn: each step adds to its conversation,
    // nothing is copied (the model reads it by reference).
    let budget = prompt::PromptBudget::of_ctx_size(context.profile.ctx_size);
    let prompt::Conversation {
        messages,
        mut history_turns,
    } = prompt::conversation(context, &skills, &memories).map_err(Stop::Failed)?;
    let mut request = ChatRequest {
        model: context.profile.name.as_str().to_owned(),
        messages,
        tools: specs,
        thinking: context.thinking,
    };
    // The tools go with every step's request.
    let with_tools = budget.less_tools(&request.tools);
    let mut retried = false;
    let mut reader = CallReader::new(&owners, &context.turn.id);
    // The tools whose results, text from outside, the model has read in
    // this turn (ADR-0030).
    let mut untrusted_sources = Vec::new();
    for _ in 0..MAX_STEPS {
        // The turn grows with its tool results (JAR-201).
        prompt::bound(&mut request.messages, &mut history_turns, with_tools);
        let (text, finish) = answer(parts, &request, cancel, events).await?;
        *usage = finish.usage.or(*usage);
        // The answer was cut mid-sentence: its text stays, but its tool
        // calls may hold arguments cut with it, so none runs (JAR-204).
        if finish.reason == FinishReason::Length {
            return say_cut(context.turn.lang, cancel, events).await;
        }
        let requested = finish.tool_calls;
        if requested.is_empty() {
            return Ok(());
        }
        let read: Vec<Result<ToolCall, String>> =
            requested.iter().map(|call| reader.read(call)).collect();
        let model_ids: Vec<String> = requested.iter().map(|call| call.id.clone()).collect();
        request.messages.push(ChatMessage::Assistant {
            text,
            tool_calls: requested,
        });

        if read.iter().all(Result::is_ok) {
            let calls = model_ids
                .into_iter()
                .zip(read.into_iter().flatten())
                .collect();
            run_plan(
                parts,
                &context.turn.id,
                calls,
                cancel,
                events,
                &mut request.messages,
                &mut untrusted_sources,
            )
            .await?;
            continue;
        }
        // One new try per turn (spec §6.2), then the turn fails.
        if retried {
            let problems: Vec<&str> = read
                .iter()
                .filter_map(|call| call.as_ref().err().map(String::as_str))
                .collect();
            return Err(Stop::Failed(format!(
                "the model sent malformed tool calls twice: {}",
                problems.join("; ")
            )));
        }
        retried = true;
        // None of the answer's calls runs: its plan is incomplete.
        request
            .messages
            .extend(model_ids.into_iter().zip(read).map(|(call_id, call)| {
                let text = match call {
                    Err(problem) => format!("Not run: {problem}. Correct the call and try again."),
                    Ok(_) => "Not run: another call of the same answer was malformed.".to_owned(),
                };
                ChatMessage::Tool { call_id, text }
            }));
    }

    // Twelve steps: the model says what it did and what is left, without tools.
    request.tools.clear();
    request
        .messages
        .push(ChatMessage::User(vec![ToolContent::Text {
            text: prompt::WRAP_UP.to_owned(),
        }]));
    // No tool is sent with this one.
    prompt::bound(&mut request.messages, &mut history_turns, budget);
    let (_, finish) = answer(parts, &request, cancel, events).await?;
    *usage = finish.usage.or(*usage);
    if finish.reason == FinishReason::Length {
        say_cut(context.turn.lang, cancel, events).await?;
    }
    Ok(())
}

/// Says the model's answer was cut by its length limit (JAR-204), in the
/// turn's language: the text received stays, and none of the cut answer's
/// tool calls runs.
async fn say_cut(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    // The line break ends the cut sentence before the notice in the
    // splitter, so the two are spoken apart.
    let text = match lang {
        Lang::Fr => "\nLa réponse est incomplète : j'ai atteint la limite de longueur.",
        Lang::En => "\nThe answer is incomplete: I reached the length limit.",
    };
    emit(events, cancel, EngineEvent::TextDelta(text.to_owned())).await
}

/// Asks the model and streams its text; returns the text and the finish.
async fn answer(
    parts: &Parts,
    request: &ChatRequest,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(String, ChatFinish), Stop> {
    let mut stream = race(cancel, parts.model.chat(request))
        .await?
        .map_err(|err| Stop::Failed(err.to_string()))?;
    let mut text = String::new();
    loop {
        match race(cancel, stream.next()).await? {
            Ok(Some(ChatEvent::Text(delta))) => {
                text.push_str(&delta);
                emit(events, cancel, EngineEvent::TextDelta(delta)).await?;
            }
            Ok(Some(ChatEvent::Speed(speed))) => {
                emit(events, cancel, EngineEvent::Speed(speed)).await?;
            }
            // Thinking is not shown nor spoken.
            Ok(Some(ChatEvent::Reasoning(_))) => {}
            Ok(Some(ChatEvent::Finished(finish))) => return Ok((text, finish)),
            Ok(None) => {
                return Err(Stop::Failed(
                    "the answer ended without finishing".to_owned(),
                ));
            }
            Err(err) => return Err(Stop::Failed(err.to_string())),
        }
    }
}

/// Has the calls of one answer reviewed together, then runs the allowed
/// ones in order, one at a time, and gives every result to the model. A
/// call whose result is text from outside joins `untrusted_sources`, which
/// the next steps' plans carry.
async fn run_plan(
    parts: &Parts,
    turn_id: &TurnId,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &mut Vec<ChatMessage>,
    untrusted_sources: &mut Vec<String>,
) -> Result<(), Stop> {
    let plan = calls.iter().map(|(_, call)| call.clone()).collect();
    let reviewed = race(
        cancel,
        parts.gate.review(turn_id, plan, untrusted_sources, cancel),
    )
    .await?;

    let mut images = Vec::new();
    for (model_id, call) in calls {
        let result = match reviewed.iter().find(|review| review.call.id == call.id) {
            Some(Reviewed {
                call: allowed,
                verdict: Verdict::Allow,
            }) => {
                emit(events, cancel, EngineEvent::ToolUse(allowed.clone())).await?;
                let result = execute(parts, turn_id, allowed, cancel).await?;
                // Read by the model from here on, whatever it says.
                if parts.gate.untrusted_output(allowed)
                    && !untrusted_sources.contains(&allowed.tool)
                {
                    untrusted_sources.push(allowed.tool.clone());
                }
                result
            }
            Some(Reviewed {
                verdict: Verdict::Refuse { reason },
                ..
            }) => error_result(&call.id, &format!("refused: {reason}")),
            // Never run a call the gate did not see.
            None => error_result(&call.id, "refused: the call was not reviewed"),
        };
        let text = result_text(&result);
        images.extend(
            result
                .content
                .iter()
                .filter(|part| matches!(part, ToolContent::Image { .. }))
                .cloned(),
        );
        // The result moves into its event: only its images were copied.
        emit(events, cancel, EngineEvent::ToolResult(result)).await?;
        messages.push(ChatMessage::Tool {
            call_id: model_id,
            text,
        });
    }
    // Chat tool messages carry text only: images follow as a user message.
    if !images.is_empty() {
        let mut parts = vec![ToolContent::Text {
            text: "Images returned by the tools above:".to_owned(),
        }];
        parts.extend(images);
        messages.push(ChatMessage::User(parts));
    }
    Ok(())
}

/// Runs one allowed call: the core's own tools here, the others through the
/// executor, within 30 s.
async fn execute(
    parts: &Parts,
    turn_id: &TurnId,
    call: &ToolCall,
    cancel: &CancellationToken,
) -> Result<ToolResult, Stop> {
    // The tool's name only: its arguments may hold a file's or a mail's content.
    tracing::debug!(tool = %call.tool, plugin = %call.plugin_id.as_str(), "running a tool call");
    if call.plugin_id.as_str() == CORE_PLUGIN {
        if call.tool == LOAD_SKILL {
            return Ok(skills::load(&parts.skills, call));
        }
        // `ui.show` only checks the view here: the orchestrator opens it.
        if call.tool == UI_SHOW {
            return Ok(match ui_show::view(call) {
                Ok(_) => text_result(&call.id, "shown".to_owned()),
                Err(err) => error_result(&call.id, &format!("unknown view: {err}")),
            });
        }
    }
    let run = async {
        if settings_tool::is_settings_tool(call) {
            return match settings_tool::run(&parts.settings, turn_id, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        parts.tools.call(turn_id, call, cancel.clone()).await
    };
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(Stop::Interrupted),
        result = run => Ok(result),
        () = tokio::time::sleep(TOOL_TIMEOUT) => Ok(error_result(
            &call.id,
            &format!("the tool did not answer within {} s", TOOL_TIMEOUT.as_secs()),
        )),
    }
}

/// Waits for `future` unless the turn is cancelled first.
/// The tools the model is offered for a turn, and the owner of each name:
/// the plugins' tools first (a name already taken, a core tool's included,
/// is refused and logged), then `ui.show`, then the settings' tools when
/// something answers them, then `load_skill` when there are skills to load.
fn tool_specs(
    registered: Vec<RegisteredTool>,
    with_skills: bool,
    with_settings: bool,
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
    owners.insert(UI_SHOW.to_owned(), PluginId::new(CORE_PLUGIN));
    specs.push(ui_show::spec());
    if with_settings {
        for spec in settings_tool::specs() {
            owners.insert(spec.name.clone(), PluginId::new(CORE_PLUGIN));
            specs.push(spec);
        }
    }
    if with_skills {
        owners.insert(LOAD_SKILL.to_owned(), PluginId::new(CORE_PLUGIN));
        specs.push(ToolSpec {
            name: LOAD_SKILL.to_owned(),
            description: "Read a skill: instructions for a kind of task.".to_owned(),
            input_schema: load_skill_schema(),
        });
    }
    (owners, specs)
}

async fn race<T>(cancel: &CancellationToken, future: impl Future<Output = T>) -> Result<T, Stop> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(Stop::Interrupted),
        value = future => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn tool(name: &str, plugin: &str) -> RegisteredTool {
        RegisteredTool {
            plugin_id: PluginId::new(plugin),
            spec: ToolSpec {
                name: name.to_owned(),
                description: String::new(),
                input_schema: json!({ "type": "object" }),
            },
        }
    }

    fn names(specs: &[ToolSpec]) -> Vec<&str> {
        specs.iter().map(|spec| spec.name.as_str()).collect()
    }

    #[test]
    fn ui_show_is_always_offered_and_belongs_to_the_core() {
        let (owners, specs) = tool_specs(Vec::new(), false, false);
        assert_eq!(names(&specs), [UI_SHOW]);
        assert_eq!(owners.get(UI_SHOW), Some(&PluginId::new(CORE_PLUGIN)));
    }

    #[test]
    fn the_settings_tools_are_offered_only_when_something_answers_them() {
        let (_, specs) = tool_specs(Vec::new(), false, true);
        let offered = names(&specs);
        for name in ["settings.get", "settings.set"] {
            assert!(offered.contains(&name), "{offered:?}");
        }
        let (_, without) = tool_specs(Vec::new(), false, false);
        assert!(!names(&without).contains(&"settings.get"), "{without:?}");
    }

    #[test]
    fn load_skill_is_offered_only_when_there_are_skills() {
        let (owners, specs) = tool_specs(Vec::new(), true, false);
        assert!(names(&specs).contains(&LOAD_SKILL));
        assert_eq!(owners.get(LOAD_SKILL), Some(&PluginId::new(CORE_PLUGIN)));
        let (_, without) = tool_specs(Vec::new(), false, false);
        assert!(!names(&without).contains(&LOAD_SKILL));
    }

    #[test]
    fn a_plugin_tool_keeps_its_owner() {
        let (owners, specs) = tool_specs(vec![tool("files.read", "jarvis.files")], false, false);
        assert_eq!(
            owners.get("files.read"),
            Some(&PluginId::new("jarvis.files"))
        );
        assert!(names(&specs).contains(&"files.read"));
    }

    #[test]
    fn a_plugin_tool_cannot_take_a_core_name_or_repeat_another() {
        let registered = vec![
            tool(UI_SHOW, "jarvis.files"),
            tool("files.read", "jarvis.files"),
            tool("files.read", "jarvis.other"),
        ];
        let (owners, specs) = tool_specs(registered, false, false);
        // `ui.show` is the core's alone: the plugin's is dropped, not doubled.
        assert_eq!(owners.get(UI_SHOW), Some(&PluginId::new(CORE_PLUGIN)));
        assert_eq!(
            names(&specs)
                .iter()
                .filter(|name| **name == UI_SHOW)
                .count(),
            1,
            "{specs:?}"
        );
        // The first plugin keeps `files.read`.
        assert_eq!(
            owners.get("files.read"),
            Some(&PluginId::new("jarvis.files"))
        );
        assert_eq!(
            names(&specs)
                .iter()
                .filter(|name| **name == "files.read")
                .count(),
            1
        );
    }
}
