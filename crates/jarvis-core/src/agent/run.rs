//! One turn of the agent loop (spec §6.2): ask the model, run the tool calls
//! it asks for, give it the results, until it answers.

use jarvis_protocol::{
    ChatFinish, ChatMessage, ChatRequest, EngineEvent, FinishReason, Lang, RequestedToolCall,
    Thinking, TokenUsage, ToolCall, ToolContent, TurnContext, TurnStatus,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::calls::CallReader;
use super::claims;
use super::given;
use super::leak;
use super::prompt;
use super::seen;
use crate::account_tool;

mod action;
mod answer;
mod attached;
mod declined;
mod deferred;
mod ending;
mod execute;
mod long_file;
mod mail;
mod on_image;
mod parts;
mod plan;
mod retry;
mod said;
mod sight;
mod stop;
mod tools;

pub(crate) use execute::TOOL_TIMEOUT;

use answer::{Answer, answer};
use attached::{Opening, open};
use mail::MailWork;
pub(crate) use parts::Parts;
use plan::{Within, run_plan};
use retry::Next;
use said::StepText;
use sight::Sight;
use stop::{Stop, emit};
use tools::{PreparedTurn, prepare, refresh_tools};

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
        None if leak::asks_for_prompt(prompt::input_text(&context.turn.input)) => {
            let text = leak::refusal(context.turn.lang).to_owned();
            emit(&events, &cancel, EngineEvent::TextDelta(text)).await
        }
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
    let lang = context.turn.lang;
    let PreparedTurn {
        owners,
        mut deferred,
        budget,
        mut with_tools,
        mut history_turns,
        mut request,
        mut retry,
        mut reading,
        memories,
    } = prepare(parts, context, cancel).await?;
    // Whether a step's tools ran, an answer was asked again, and what they
    // did for a mail.
    let (mut retried, mut acted, mut mail) = (false, false, MailWork::default());
    let thinking = Thinking::from_setting(context.thinking);
    let mut reader = CallReader::new(owners, &context.turn.id);
    let (messages, files) = (&mut request.messages, reading.within(with_tools));
    let mut opening = open(parts, context, &mut reader, messages, files, cancel, events).await?;
    retry.after_opening(opening.end);
    for _ in 0..MAX_STEPS {
        // The turn grows with its tool results.
        prompt::bound(&mut request.messages, &mut history_turns, with_tools);
        prompt::fits(&request.messages, &request.tools, context.profile.ctx_size)
            .map_err(Stop::ContextFull)?;
        // Only a second try or a step that checks thinks otherwise.
        let step = retry.step(acted, request.thinking != thinking, thinking);
        let shown = (step, opening.sight(acted));
        let Answer::Given { text, finish, said } =
            answer(parts, &request, shown, lang, cancel, events).await?
        else {
            let Some(second) = finish_no_calls(retry.after_cut(), lang, cancel, events).await?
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
            return ending::say_cut(lang, cancel, events).await;
        }
        let requested = finish.tool_calls;
        if requested.is_empty() {
            let next = retry.after_answer(&text, thinking, acted, said);
            if next == Next::Finish {
                return correct_mail(parts, &text, mail, lang, cancel, events).await;
            }
            let Some(second) = finish_no_calls(next, lang, cancel, events).await? else {
                return Ok(());
            };
            request.thinking = second;
            continue;
        }
        let read = read_calls(parts, &mut reader, &requested, &request.messages);
        let model_ids: Vec<String> = requested.iter().map(|call| call.id.clone()).collect();
        request.messages.push(assistant_answer(text, requested));

        if read.iter().all(Result::is_ok) {
            let calls = model_ids.into_iter().zip(read.into_iter().flatten());
            let calls = calls.collect();
            let aside = set_aside(parts, context, &mut opening, calls, &request.messages);
            // A call that never ran backs no claim.
            acted |= !aside.calls.is_empty();
            deferred.set_room(budget.tools_share(), &request.tools);
            // A deferred tool called without loading it is loaded, not run.
            let (calls, held) = deferred.hold(aside.calls);
            let within = Within::new(&context.turn, &deferred, reading.within(with_tools));
            let (messages, sources) = (&mut request.messages, &mut opening.untrusted_sources);
            // Before the images of the calls that run, which a message of
            // the user's holds: every call is answered first.
            messages.extend(held.into_iter().chain(aside.answers));
            let outcome = run_plan(parts, within, calls, cancel, events, messages, sources).await?;
            mail = mail.max(outcome.mail);
            retry.after_plan(outcome.end, outcome.changed);
            if outcome.tools_joined || aside.already_linked {
                let refreshed = refresh_tools(
                    parts,
                    context,
                    budget,
                    &mut deferred,
                    &memories,
                    &mut request,
                    cancel,
                )
                .await?;
                reader.set_owners(refreshed.owners);
                with_tools = refreshed.with_tools;
            } else if deferred.add_asked(&mut request.tools) {
                with_tools = budget.less_tools(&request.tools);
            }
            if let Some(quiet) = outcome.quiet {
                return ending::end_quietly(quiet, context, said, cancel, events).await;
            }
            opening.on_image.settle(&mut request);
            continue;
        }
        // One new try per turn (spec §6.2), then the turn fails.
        if std::mem::replace(&mut retried, true) {
            return Err(malformed_twice(&read));
        }
        request.messages.extend(not_run(model_ids, read));
    }

    let usage_end =
        finish_turn(parts, request, history_turns, budget, lang, cancel, events).await?;
    *usage = usage_end.or(*usage);
    Ok(())
}

/// Each call the model `requested`, read, or what is wrong with it. An id it
/// passes must come from a tool result (ADR-0112).
fn read_calls(
    parts: &Parts,
    reader: &mut CallReader<'_>,
    requested: &[RequestedToolCall],
    messages: &[ChatMessage],
) -> Vec<Result<ToolCall, String>> {
    requested
        .iter()
        .map(|call| seen::checked(&*parts.gate, reader.read(call)?, messages))
        .collect()
}

/// The calls of one answer, those that must not run answered instead.
struct SetAside {
    calls: Vec<(String, ToolCall)>,
    answers: Vec<ChatMessage>,
    /// Whether one asked to link an account linked since the turn began, or
    /// in it: that account's tools join the turn.
    already_linked: bool,
}

/// Sets aside the calls with an address nobody gave (`given`) and those that
/// link an account already linked (`account_tool`) or one the user said « not
/// now » to (`declined`), or that turn away from the image the request is
/// about (`on_image`).
fn set_aside(
    parts: &Parts,
    context: &TurnContext,
    opening: &mut Opening,
    calls: Vec<(String, ToolCall)>,
    messages: &[ChatMessage],
) -> SetAside {
    let (calls, mut answers) = given::split(calls, messages);
    let (calls, linked) = account_tool::split_linked(calls, &parts.connections_tool.linkable());
    let already_linked = !linked.is_empty();
    let (calls, refused) = declined::split(calls, context, messages);
    let (calls, off_image) = opening.on_image.split(&*parts.gate, calls, messages);
    answers.extend(linked.into_iter().chain(refused).chain(off_image));
    SetAside {
        calls,
        answers,
        already_linked,
    }
}

/// The assistant's answer with the calls it asks for.
fn assistant_answer(text: String, tool_calls: Vec<RequestedToolCall>) -> ChatMessage {
    ChatMessage::Assistant { text, tool_calls }
}

/// The end of a turn after its steps: the wrap-up, and the notice when the
/// answer was cut at the length limit; returns the wrap-up's token usage.
async fn finish_turn(
    parts: &Parts,
    request: ChatRequest,
    history_turns: Vec<usize>,
    budget: prompt::PromptBudget,
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Option<TokenUsage>, Stop> {
    let finish = wrap_up(parts, request, history_turns, budget, lang, cancel, events).await?;
    if finish.reason == FinishReason::Length {
        ending::say_cut(lang, cancel, events).await?;
    }
    Ok(finish.usage)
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
        Next::SayNotChecked => {
            ending::say_not_checked(lang, cancel, events).await?;
            Ok(None)
        }
        Next::SayRefused => {
            ending::say_refused(lang, cancel, events).await?;
            Ok(None)
        }
        Next::Finish => Ok(None),
    }
}

/// Ends the turn on `text`, the model's answer, after saying what it got
/// wrong about a mail, if anything (`MailWork::correction`).
async fn correct_mail(
    parts: &Parts,
    text: &str,
    mail: MailWork,
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let Some(claim) = claims::mail_claimed(text) else {
        return Ok(());
    };
    let linked = parts.connections_tool.known().iter().any(|c| c.connected);
    match mail.correction(claim, lang, linked) {
        Some(correction) => emit(events, cancel, EngineEvent::TextDelta(correction)).await,
        None => Ok(()),
    }
}

/// After twelve steps, the model says what it did and what is left,
/// without tools; returns how its answer finished.
async fn wrap_up(
    parts: &Parts,
    mut request: ChatRequest,
    mut history_turns: Vec<usize>,
    budget: prompt::PromptBudget,
    lang: Lang,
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
    let shown = (StepText::open(), Sight::default());
    let answered = answer(parts, &request, shown, lang, cancel, events).await?;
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

#[cfg(test)]
mod tests;
