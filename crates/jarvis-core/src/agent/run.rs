//! One turn of the agent loop (spec §6.2): ask the model, run the tool calls
//! it asks for, give it the results, until it answers.

use jarvis_protocol::{
    ChatFinish, ChatMessage, ChatRequest, EngineEvent, FinishReason, Lang, MemoryItem, Thinking,
    TokenUsage, ToolCall, ToolContent, Turn, TurnContext, TurnStatus,
};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::calls::{CallReader, refused_result, result_text};
use super::ports::{PlanFacts, RegisteredTool, Reviewed, Verdict};
use super::prompt;
use super::seen;
use crate::quiet_tool::{self, Quiet};
use crate::settings_tool;

mod action;
mod answer;
mod deferred;
mod ending;
mod execute;
mod parts;
mod retry;
mod said;
mod stop;
mod tools;

use deferred::Deferred;
pub(crate) use execute::TOOL_TIMEOUT;
use execute::execute;

use answer::{Answer, answer};
pub(crate) use parts::Parts;
use retry::{Next, Retry};
use said::StepText;
use stop::{Stop, emit, race};
use tools::{fit_tools, offered_tools};

/// Tool steps per turn before the model must wrap up (spec §6.2).
pub(crate) const MAX_STEPS: usize = 12;

/// Runs the turn and sends its events, always ending with
/// [`EngineEvent::Done`] and nothing after.
pub(crate) async fn run(
    parts: Parts,
    context: TurnContext,
    cancel: CancellationToken,
    events: mpsc::Sender<EngineEvent>,
) {
    let mut usage = None;
    let outcome = match &context.action {
        Some(action) => action::run(&parts, &context.turn, action, &cancel, &events).await,
        None => turn(&parts, &context, &cancel, &events, &mut usage).await,
    };
    let done = match outcome {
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
        Err(Stop::Failed(error)) => failed(error, usage),
        Err(Stop::ContextFull(error)) => {
            // Said only while someone reads the turn.
            if ending::say_too_long(context.turn.lang, &cancel, &events)
                .await
                .is_ok()
            {
                failed(error, usage)
            } else {
                EngineEvent::Done {
                    status: TurnStatus::Interrupted,
                    error: None,
                    usage,
                }
            }
        }
    };
    // Waited for, not raced with the cancel: the orchestrator reads a turn
    // until its `Done`, or drops the stream, which ends this send.
    if events.send(done).await.is_err() {
        tracing::debug!("the turn ended after its stream was dropped");
    }
}

/// The end of a failed turn. The HUD says the turn failed in the user's
/// words; the reason is for the log.
fn failed(error: String, usage: Option<TokenUsage>) -> EngineEvent {
    tracing::warn!(reason = %error, "the turn failed");
    EngineEvent::Done {
        status: TurnStatus::Failed,
        error: Some(error),
        usage,
    }
}

/// The turn's failure when the model's tool calls are malformed again.
fn malformed_twice(read: &[Result<ToolCall, String>]) -> Stop {
    let problems: Vec<&str> = read
        .iter()
        .filter_map(|call| call.as_ref().err().map(String::as_str))
        .collect();
    Stop::Failed(format!(
        "the model sent malformed tool calls twice: {}",
        problems.join("; ")
    ))
}

async fn turn(
    parts: &Parts,
    context: &TurnContext,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    usage: &mut Option<TokenUsage>,
) -> Result<(), Stop> {
    let PreparedTurn {
        owners,
        deferred,
        budget,
        mut with_tools,
        mut history_turns,
        mut request,
    } = prepare(parts, context, cancel).await?;
    let mut retried = false;
    // Whether a step's tools ran, and an answer asked again.
    let mut acted = false;
    let mut retry = Retry::default();
    let thinking = request.thinking;
    let mut reader = CallReader::new(&owners, &context.turn.id);
    // The tools whose results, text from outside, the model has read in
    // this turn (ADR-0030).
    let mut untrusted_sources = Vec::new();
    for _ in 0..MAX_STEPS {
        // The turn grows with its tool results.
        prompt::bound(&mut request.messages, &mut history_turns, with_tools);
        prompt::fits(&request.messages, &request.tools, context.profile.ctx_size)
            .map_err(Stop::ContextFull)?;
        // Only the second try thinks otherwise than the turn.
        let step = retry.step(acted, request.thinking != thinking, thinking);
        let Answer::Given { text, finish, said } =
            answer(parts, &request, step, cancel, events).await?
        else {
            let Some(second) =
                finish_no_calls(retry.after_cut(), context.turn.lang, cancel, events).await?
            else {
                return Ok(());
            };
            request.thinking = second;
            continue;
        };
        *usage = finish.usage.or(*usage);
        request.thinking = thinking;
        // The answer was cut mid-sentence: its text stays, but its tool
        // calls may hold arguments cut with it, so none runs.
        if finish.reason == FinishReason::Length {
            return ending::say_cut(context.turn.lang, cancel, events).await;
        }
        let requested = finish.tool_calls;
        if requested.is_empty() {
            let next = retry.after_answer(&text, thinking, acted, said);
            let Some(second) = finish_no_calls(next, context.turn.lang, cancel, events).await?
            else {
                return Ok(());
            };
            request.thinking = second;
            continue;
        }
        // An id the model passes must come from a tool result (ADR-0112).
        let read: Vec<Result<ToolCall, String>> = requested
            .iter()
            .map(|call| seen::checked(&*parts.gate, reader.read(call)?, &request.messages))
            .collect();
        let model_ids: Vec<String> = requested.iter().map(|call| call.id.clone()).collect();
        request.messages.push(ChatMessage::Assistant {
            text,
            tool_calls: requested,
        });

        if read.iter().all(Result::is_ok) {
            let calls: Vec<(String, ToolCall)> = model_ids
                .into_iter()
                .zip(read.into_iter().flatten())
                .collect();
            acted = true;
            deferred.set_room(budget.tools_share(), &request.tools);
            // A deferred tool called without loading it is loaded, not run.
            let (calls, held) = deferred.hold(calls);
            let within = Within {
                turn: &context.turn,
                deferred: &deferred,
            };
            let (messages, sources) = (&mut request.messages, &mut untrusted_sources);
            let quiet = run_plan(parts, within, calls, cancel, events, messages, sources).await?;
            request.messages.extend(held);
            if deferred.add_asked(&mut request.tools) {
                with_tools = budget.less_tools(&request.tools);
            }
            match quiet {
                None => continue,
                Some(quiet) => {
                    return ending::end_quietly(quiet, context, said, cancel, events).await;
                }
            }
        }
        // One new try per turn (spec §6.2), then the turn fails.
        if retried {
            return Err(malformed_twice(&read));
        }
        retried = true;
        request.messages.extend(not_run(model_ids, read));
    }

    let finish = wrap_up(parts, request, history_turns, budget, cancel, events).await?;
    *usage = finish.usage.or(*usage);
    if finish.reason == FinishReason::Length {
        ending::say_cut(context.turn.lang, cancel, events).await?;
    }
    Ok(())
}

/// The request, tool owners and context budget built once at the start of a
/// turn.
struct PreparedTurn {
    owners: std::collections::HashMap<String, jarvis_protocol::PluginId>,
    deferred: Deferred,
    budget: prompt::PromptBudget,
    with_tools: prompt::PromptBudget,
    history_turns: Vec<usize>,
    request: ChatRequest,
}

async fn prepare(
    parts: &Parts,
    context: &TurnContext,
    cancel: &CancellationToken,
) -> Result<PreparedTurn, Stop> {
    let skills = parts.skills.read().list();
    let (registered, memories) = listed_and_recalled(parts, context, cancel).await?;
    let (mut owners, specs) = offered_tools(parts, registered, !skills.is_empty());
    // Each is named in the prompt, for `plugins.enable` to turn it on.
    let off = parts.plugins_tool.off();
    let budget = prompt::PromptBudget::of_ctx_size(context.profile.ctx_size);
    // The connections' tools past a tenth of the context wait for
    // `tools.load`; the owners keep them, so a call to one is read.
    let (specs, deferred) = Deferred::split(&mut owners, specs, context.profile.ctx_size);
    let specs = fit_tools(&mut owners, specs, budget.tools_share());
    let prompt::Conversation {
        messages,
        history_turns,
    } = prompt::conversation(context, &skills, &off, &memories).map_err(Stop::Failed)?;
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

/// Applies `next` after a step with no tool call: returns `Some(thinking)`
/// when the loop asks the model again, or `None` when the turn ends.
async fn finish_no_calls(
    next: Next,
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Option<Thinking>, Stop> {
    match next {
        Next::AskAgain {
            thinking,
            add_newline,
        } => {
            if add_newline {
                emit(events, cancel, EngineEvent::TextDelta("\n".to_owned())).await?;
            }
            Ok(Some(thinking))
        }
        Next::SayNotDone { after_text } => {
            ending::say_not_done(lang, after_text, cancel, events).await?;
            Ok(None)
        }
        Next::Finish => Ok(None),
    }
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

/// After twelve steps, the model says what it did and what is left,
/// without tools; returns how its answer finished.
async fn wrap_up(
    parts: &Parts,
    mut request: ChatRequest,
    mut history_turns: Vec<usize>,
    budget: prompt::PromptBudget,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<ChatFinish, Stop> {
    request.tools.clear();
    request
        .messages
        .push(ChatMessage::User(vec![ToolContent::Text {
            text: prompt::WRAP_UP.to_owned(),
        }]));
    // No tool is sent with this one.
    prompt::bound(&mut request.messages, &mut history_turns, budget);
    // An open step is never cut.
    let answered = answer(parts, &request, StepText::open(), cancel, events).await?;
    match answered {
        Answer::Given { finish, .. } => Ok(finish),
        Answer::Cut => Err(Stop::Failed("the wrap-up was cut".to_owned())),
    }
}

/// The results of an answer with a malformed call: none of its calls runs,
/// as its plan is incomplete, and each says why.
fn not_run(
    model_ids: Vec<String>,
    read: Vec<Result<ToolCall, String>>,
) -> impl Iterator<Item = ChatMessage> {
    model_ids.into_iter().zip(read).map(|(call_id, call)| {
        let text = match call {
            Err(problem) => format!("Not run: {problem}. Correct the call and try again."),
            Ok(_) => "Not run: another call of the same answer was malformed.".to_owned(),
        };
        ChatMessage::Tool { call_id, text }
    })
}

/// The turn a plan runs in, and the tools it may load.
#[derive(Clone, Copy)]
struct Within<'a> {
    turn: &'a Turn,
    deferred: &'a Deferred,
}

/// Has the calls of one answer reviewed together, then runs the allowed
/// ones in order, one at a time, and gives every result to the model. A
/// call whose result is text from outside joins `untrusted_sources`, which
/// the next steps' plans carry. Returns how an allowed `listen.pause` or
/// `turn.stop` ends the turn, a stop over a pause.
async fn run_plan(
    parts: &Parts,
    Within { turn, deferred }: Within<'_>,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &mut Vec<ChatMessage>,
    untrusted_sources: &mut Vec<String>,
) -> Result<Option<Quiet>, Stop> {
    // Every call of the answer waits for its tool to load: no plan to review.
    if calls.is_empty() {
        return Ok(None);
    }
    let turn_id = &turn.id;
    let mut quiet = None;
    let plan: Vec<ToolCall> = calls.iter().map(|(_, call)| call.clone()).collect();
    let settings_now = settings_tool::current_values(&parts.settings, &plan);
    let plugins_off = parts.plugins_tool.left_off(&plan);
    let facts = PlanFacts {
        lang: turn.lang,
        untrusted_sources,
        settings_now: &settings_now,
        plugins_off: &plugins_off,
    };
    let reviewed = race(cancel, parts.gate.review(turn_id, plan, &facts, cancel)).await?;

    let mut images = Vec::new();
    for (model_id, call) in calls {
        let (result, duration) = match reviewed.iter().find(|review| review.call.id == call.id) {
            Some(Reviewed {
                call: allowed,
                verdict: Verdict::Allow,
            }) => {
                emit(events, cancel, EngineEvent::ToolUse(allowed.clone())).await?;
                if let Some(wait) = parts.gate.slow(allowed, turn.lang) {
                    emit(events, cancel, EngineEvent::ToolSlow(wait)).await?;
                }
                // Timed here, where the tool runs: the events reach the bus
                // when the orchestrator reads them, a call and its result
                // possibly together.
                let started = Instant::now();
                let result = execute(parts, deferred, turn_id, allowed, cancel)
                    .await
                    .ok_or(Stop::Interrupted)?;
                let duration = started.elapsed();
                quiet = match (quiet, quiet_tool::quiet(allowed)) {
                    (Some(Quiet::Stop), _) | (_, Some(Quiet::Stop)) => Some(Quiet::Stop),
                    (Some(Quiet::Pause), _) | (_, Some(Quiet::Pause)) => Some(Quiet::Pause),
                    (None, None) => None,
                };
                // Read by the model from here on, whatever it says.
                if parts.gate.untrusted_output(allowed)
                    && !untrusted_sources.contains(&allowed.tool)
                {
                    untrusted_sources.push(allowed.tool.clone());
                }
                (result, Some(duration))
            }
            Some(Reviewed {
                call: refused,
                verdict: Verdict::Refuse { reason },
            }) => {
                // Kept in the turn, so the history and a snapshot show it
                // refused; it never started, so no `tool_use` goes out. The
                // reviewed call carries the summary the gate filled.
                emit(events, cancel, EngineEvent::ToolRefused(refused.clone())).await?;
                (refused_result(&call.id, reason), None)
            }
            // Never run a call the gate did not see, and let the turn show
            // why.
            None => {
                emit(events, cancel, EngineEvent::ToolRefused(call.clone())).await?;
                (refused_result(&call.id, "the call was not reviewed"), None)
            }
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
        emit(events, cancel, EngineEvent::ToolResult { result, duration }).await?;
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
    Ok(quiet)
}

#[cfg(test)]
mod tests;
