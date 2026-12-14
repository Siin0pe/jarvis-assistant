//! One turn of the agent loop (spec §6.2): ask the model, run the tool calls
//! it asks for, give it the results, until it answers.

use std::time::Duration;

use jarvis_protocol::{
    CORE_PLUGIN, ChatEvent, ChatFinish, ChatMessage, ChatRequest, EngineEvent, FinishReason,
    Thinking, TokenUsage, ToolCall, ToolContent, ToolResult, Turn, TurnContext, TurnId, TurnStatus,
};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::calls::{CallReader, error_result, refused_result, result_text, text_result};
use super::claims;
use super::ports::{PlanFacts, Reviewed, Verdict};
use super::prompt;
use super::skills::{self, LOAD_SKILL};
use crate::connections_tool;
use crate::memory_tool;
use crate::plugins_tool;
use crate::quiet_tool::{self, Quiet};
use crate::settings_tool;
use crate::ui_show::{self, UI_SHOW};

mod action;
mod ending;
mod parts;
mod said;
mod tools;

pub(crate) use parts::Parts;
use said::StepText;
use tools::{fit_tools, offered_tools};

/// Tool steps per turn before the model must wrap up (spec §6.2).
pub(crate) const MAX_STEPS: usize = 12;

/// Longest wait for one tool call (spec §6.2).
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(30);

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
        Err(Stop::Failed(error)) => {
            // The HUD says the turn failed in the user's words; the reason
            // is for the log.
            tracing::warn!(reason = %error, "the turn failed");
            EngineEvent::Done {
                status: TurnStatus::Failed,
                error: Some(error),
                usage,
            }
        }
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

    let (mut owners, specs) = offered_tools(parts, registered, !skills.is_empty());
    // Each is named in the prompt, for `plugins.enable` to turn it on.
    let off = parts.plugins_tool.off();

    // One request for the whole turn: each step adds to its conversation,
    // nothing is copied (the model reads it by reference).
    let budget = prompt::PromptBudget::of_ctx_size(context.profile.ctx_size);
    let specs = fit_tools(&mut owners, specs, budget.tools_share());
    let prompt::Conversation {
        messages,
        mut history_turns,
    } = prompt::conversation(context, &skills, &off, &memories).map_err(Stop::Failed)?;
    let mut request = ChatRequest {
        model: context.profile.name.as_str().to_owned(),
        messages,
        tools: specs,
        thinking: Thinking::from_setting(context.thinking),
    };
    // The tools go with every step's request.
    let with_tools = budget.less_tools(&request.tools);
    let mut retried = false;
    // Whether a step's tools ran, and whether an answer that claimed an
    // action was asked again (`claims::second_try`).
    let mut acted = false;
    let mut asked_again = false;
    let thinking = request.thinking;
    let mut reader = CallReader::new(&owners, &context.turn.id);
    // The tools whose results, text from outside, the model has read in
    // this turn (ADR-0030).
    let mut untrusted_sources = Vec::new();
    for _ in 0..MAX_STEPS {
        // The turn grows with its tool results.
        prompt::bound(&mut request.messages, &mut history_turns, with_tools);
        prompt::fits(&request.messages, &request.tools, context.profile.ctx_size)
            .map_err(Stop::Failed)?;
        // Only the second try thinks otherwise than the turn.
        let step = StepText::of_step(acted, request.thinking != thinking);
        let (text, finish, said) = answer(parts, &request, step, cancel, events).await?;
        *usage = finish.usage.or(*usage);
        request.thinking = thinking;
        // The answer was cut mid-sentence: its text stays, but its tool
        // calls may hold arguments cut with it, so none runs.
        if finish.reason == FinishReason::Length {
            return ending::say_cut(context.turn.lang, cancel, events).await;
        }
        let requested = finish.tool_calls;
        if requested.is_empty() {
            if let Some(second) = claims::second_try(&text, thinking, acted || asked_again) {
                asked_again = true;
                request.thinking = second;
                // Ends the first answer's sentence before the next step's.
                emit(events, cancel, EngineEvent::TextDelta("\n".to_owned())).await?;
                continue;
            }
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
            acted = true;
            let (turn, messages, sources) =
                (&context.turn, &mut request.messages, &mut untrusted_sources);
            let quiet = run_plan(parts, turn, calls, cancel, events, messages, sources).await?;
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
    let (_, finish, _) = answer(parts, &request, StepText::open(), cancel, events).await?;
    Ok(finish)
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

/// Asks the model and streams the text of the step that `step` lets out;
/// returns the model's whole text, the finish, and whether any of its text
/// was said.
async fn answer(
    parts: &Parts,
    request: &ChatRequest,
    mut step: StepText,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(String, ChatFinish, bool), Stop> {
    let mut said = false;
    let mut stream = race(cancel, parts.model.chat(request))
        .await?
        .map_err(|err| Stop::Failed(err.to_string()))?;
    loop {
        match race(cancel, stream.next()).await? {
            Ok(Some(ChatEvent::Text(delta))) => {
                if let Some(out) = step.feed(&delta) {
                    said |= !out.trim().is_empty();
                    emit(events, cancel, EngineEvent::TextDelta(out)).await?;
                }
            }
            Ok(Some(ChatEvent::Speed(speed))) => {
                emit(events, cancel, EngineEvent::Speed(speed)).await?;
            }
            // Thinking is not shown nor spoken.
            Ok(Some(ChatEvent::Reasoning(_))) => {}
            Ok(Some(ChatEvent::Finished(finish))) => {
                // A cut answer runs none of its calls: its text stays.
                let calls = finish.reason != FinishReason::Length && !finish.tool_calls.is_empty();
                let (text, rest) = step.finish(calls);
                if let Some(rest) = rest {
                    said |= !rest.trim().is_empty();
                    emit(events, cancel, EngineEvent::TextDelta(rest)).await?;
                }
                return Ok((text, finish, said));
            }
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
/// the next steps' plans carry. Returns how an allowed `listen.pause` or
/// `turn.stop` ends the turn, a stop over a pause.
async fn run_plan(
    parts: &Parts,
    turn: &Turn,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &mut Vec<ChatMessage>,
    untrusted_sources: &mut Vec<String>,
) -> Result<Option<Quiet>, Stop> {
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
                let result = execute(parts, turn_id, allowed, cancel).await?;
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
        // The turn's relay pauses listening or cuts the voice when it sees
        // the call; the loop then ends the turn.
        if let Some(quiet) = quiet_tool::quiet(call) {
            return Ok(text_result(&call.id, quiet_tool::result(quiet).to_owned()));
        }
        // `ui.show` only checks the view here: the orchestrator opens it.
        if call.tool == UI_SHOW {
            return Ok(match ui_show::view(call) {
                Ok(view) => text_result(&call.id, ui_show::result(&view)),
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
        if memory_tool::is_remember(call) {
            return match memory_tool::run(&parts.memory_tool, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if plugins_tool::is_list(call) {
            return match plugins_tool::list(&parts.plugins_tool) {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if plugins_tool::is_enable(call) {
            return match plugins_tool::run(&parts.plugins_tool, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if connections_tool::is_add(call) {
            return match connections_tool::run(&parts.connections_tool, call).await {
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
async fn race<T>(cancel: &CancellationToken, future: impl Future<Output = T>) -> Result<T, Stop> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(Stop::Interrupted),
        value = future => Ok(value),
    }
}

#[cfg(test)]
mod tests;
