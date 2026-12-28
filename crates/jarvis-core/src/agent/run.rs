//! One turn of the agent loop (spec §6.2): ask the model, run the tool calls
//! it asks for, give it the results, until it answers.

use jarvis_protocol::{
    ChatMessage, ChatRequest, EngineEvent, FinishReason, Lang, RequestedToolCall, Thinking,
    TokenUsage, ToolCall, ToolContent, TurnContext, TurnStatus,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::calls::CallReader;
use super::claims;
use super::given;
use super::prompt;
use super::tool_ids;
use crate::account_tool;

mod action;
mod answer;
mod declined;
mod deferred;
mod ending;
mod exact;
mod execute;
mod mail;
mod parts;
mod plan;
mod repeat;
mod retry;
mod said;
mod stop;
mod tools;
mod written;

pub(crate) use execute::TOOL_TIMEOUT;

use answer::{Answer, answer};
use deferred::Deferred;
use mail::MailWork;
pub(crate) use parts::Parts;
use plan::{Calls, Within, run_plan};
use repeat::Repeats;
use retry::{Next, Retry};
use said::StepText;
use stop::{Stop, emit};
use tools::{PreparedTurn, prepare, refresh_tools};
use written::Written;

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

/// One new try per turn for an answer with a malformed call (spec §6.2), then
/// the turn fails.
fn retry_malformed(
    retried: &mut bool,
    retry: &mut Retry,
    request: &mut ChatRequest,
    model_ids: Vec<String>,
    read: Vec<Result<ToolCall, String>>,
) -> Result<(), Stop> {
    if std::mem::replace(retried, true) {
        return Err(malformed_twice(&read));
    }
    retry.note_calls(Calls::NotAllDone);
    request.messages.extend(not_run(model_ids, read));
    Ok(())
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
    } = prepare(parts, context, cancel).await?;
    // Whether a step's tools ran, an answer was asked again, and what they
    // did for a mail.
    let (mut retried, mut acted, mut mail) = (false, false, MailWork::default());
    let thinking = Thinking::from_setting(context.thinking);
    let mut reader = CallReader::new(owners, &context.turn.id);
    // The tools whose results, text from outside, the model has read in
    // this turn (ADR-0030).
    let mut untrusted_sources = Vec::new();
    let (mut repeats, mut written) = (Repeats::default(), Written::default());
    for _ in 0..MAX_STEPS {
        let size = context.profile.ctx_size;
        let kept = make_room(&mut request, &mut history_turns, with_tools, &retry, size)?;
        // Only a second try or a step that checks thinks otherwise.
        let step = written.step(|| retry.step(acted, request.thinking != thinking, thinking));
        let answered = answer(parts, &request, step, cancel, events).await?;
        request.messages.truncate(kept);
        let Answer::Given { text, finish, said } = answered else {
            let next = retry.after_cut();
            let Some(second) = finish_no_calls(next, &retry, lang, cancel, events).await? else {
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
            return ending::after_cut(written.into_waiting(), said, lang, cancel, events).await;
        }
        let requested = finish.tool_calls;
        if requested.is_empty() {
            let next = retry.after_answer(&text, thinking, acted, said);
            let messages = &mut request.messages;
            if (written.after_answer(next, &text, said, messages, cancel, events)).await? {
                continue;
            }
            if next == Next::Finish {
                return correct_mail(parts, &text, mail, lang, cancel, events, &reader).await;
            }
            let Some(second) = finish_no_calls(next, &retry, lang, cancel, events).await? else {
                return Ok(());
            };
            request.thinking = second;
            continue;
        }
        let read = read_calls(parts, &mut reader, &requested, &request.messages);
        let model_ids: Vec<String> = requested.iter().map(|call| call.id.clone()).collect();
        written.push_calls(text, said, requested, &mut request.messages);

        if read.iter().all(Result::is_ok) {
            let calls = paired(model_ids, read);
            deferred.set_room(budget.tools_share(), &request.tools);
            let messages = &request.messages;
            let aside = set_aside(
                parts, context, &deferred, &mut retry, calls, messages, &reader,
            );
            acted |= aside.acted;
            let within = Within::new(&context.turn, &deferred);
            let (messages, sources) = (&mut request.messages, &mut untrusted_sources);
            let calls = aside.calls;
            let proposed: Vec<String> = calls.iter().map(|(_, call)| call.tool.clone()).collect();
            let outcome = run_plan(parts, within, calls, cancel, events, messages, sources).await?;
            written.note(outcome.words, outcome.calls);
            request.messages.extend(aside.answers);
            mail = mail.max(outcome.mail);
            retry.note_calls(outcome.calls);
            if let Some(next) = retry.after_plan(&proposed, outcome.end, outcome.changed) {
                let ended = finish_no_calls(next, &retry, lang, cancel, events).await;
                return ended.map(drop);
            }
            if outcome.tools_joined || aside.already_linked {
                let refreshed =
                    refresh_tools(parts, context, budget, &mut deferred, &mut request, cancel)
                        .await?;
                reader.set_owners(refreshed.owners);
                with_tools = refreshed.with_tools;
            } else if deferred.add_asked(&mut request.tools) {
                with_tools = budget.less_tools(&request.tools);
            }
            if let Some(quiet) = outcome.quiet {
                return ending::end_quietly(quiet, context, said, cancel, events).await;
            }
            if repeats.note(aside.counted, &outcome.done, &aside.loading) {
                break;
            }
            continue;
        }
        retry_malformed(&mut retried, &mut retry, &mut request, model_ids, read)?;
    }

    let did = (mail, acted, written.into_waiting());
    let last = Last(request, history_turns, budget, repeats, retry, did, reader);
    let usage_end = wrap_up(parts, last, lang, cancel, events).await?;
    *usage = usage_end.or(*usage);
    Ok(())
}

/// Makes the next request fit, then adds what its step alone reads: the line
/// of a second try for an awaited tool. Returns how many messages the
/// conversation keeps after it: kept, the line's arguments would pass for the
/// user's words (`given.rs`).
fn make_room(
    request: &mut ChatRequest,
    history_turns: &mut Vec<usize>,
    with_tools: prompt::PromptBudget,
    retry: &Retry,
    ctx_size: u32,
) -> Result<usize, Stop> {
    let line = retry.second_try_line().map(user_line);
    let added = usize::from(line.is_some());
    request.messages.extend(line);
    // The turn grows with its tool results.
    prompt::bound(&mut request.messages, history_turns, with_tools);
    prompt::fits(&request.messages, &request.tools, ctx_size).map_err(Stop::ContextFull)?;
    Ok(request.messages.len() - added)
}

/// A line of the core's, given to the model as a message of the user's.
fn user_line(text: String) -> ChatMessage {
    ChatMessage::User(vec![ToolContent::Text { text }])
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
        .map(|call| tool_ids::checked(&*parts.gate, reader.read(call)?, messages))
        .collect()
}

/// The calls of one answer, those that must not run answered instead.
struct SetAside {
    /// The answer's calls as `repeat.rs` counts them, those set aside too.
    counted: Vec<repeat::Tried>,
    calls: Vec<(String, ToolCall)>,
    answers: Vec<ChatMessage>,
    /// Whether a call is left to run or to load: one that never ran backs no
    /// claim.
    acted: bool,
    /// The calls held until their tool is loaded, to be asked again.
    loading: Vec<String>,
    /// Whether one asked to link an account linked since the turn began, or
    /// in it: that account's tools join the turn.
    already_linked: bool,
}

/// Sets aside the calls with an address nobody gave (`given`) and those that
/// link an account already linked (`account_tool`) or one the user said « not
/// now » to (`declined`); holds those of a tool not loaded yet.
fn set_aside(
    parts: &Parts,
    context: &TurnContext,
    deferred: &Deferred,
    retry: &mut Retry,
    calls: Vec<(String, ToolCall)>,
    messages: &[ChatMessage],
    reader: &CallReader<'_>,
) -> SetAside {
    let counted = repeat::tries(&calls);
    let (calls, mut answers) = given::split(calls, messages);
    let linkable = parts.connections_tool.linkable();
    let (calls, linked) = account_tool::split_linked(calls, &linkable, reader.serves_mail());
    let already_linked = !linked.is_empty();
    let (calls, refused) = declined::split(calls, context, messages);
    answers.extend(linked.into_iter().chain(refused));
    let acted = !calls.is_empty();
    let set_aside_one = !answers.is_empty();
    // A deferred tool called without loading it is loaded, not run.
    let (calls, mut held, loading) = deferred.hold(calls);
    let cannot_load = held.len() > loading.len();
    held.append(&mut answers);
    if set_aside_one || cannot_load {
        retry.note_calls(Calls::NotAllDone);
    }
    SetAside {
        counted,
        calls,
        answers: held,
        acted,
        loading,
        already_linked,
    }
}

/// Each call that was `read`, with the id the model gave it.
fn paired(model_ids: Vec<String>, read: Vec<Result<ToolCall, String>>) -> Vec<(String, ToolCall)> {
    model_ids
        .into_iter()
        .zip(read.into_iter().flatten())
        .collect()
}

/// Applies `next` after a step with no tool call: returns `Some(thinking)`
/// when the loop asks the model again, or `None` when the turn ends.
async fn finish_no_calls(
    next: Next,
    retry: &Retry,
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
            // A wait the « non » did not end keeps its question.
            if let Some(pending) = retry.unanswered() {
                ending::say_reminder(pending.reminder(lang), true, cancel, events).await?;
            }
            Ok(None)
        }
        Next::SayReminder { after_text } => {
            if let Some(pending) = retry.pending() {
                let reminder = pending.reminder(lang);
                ending::say_reminder(reminder, after_text, cancel, events).await?;
            }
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
    reader: &CallReader<'_>,
) -> Result<(), Stop> {
    let Some(claim) = claims::mail_claimed(text) else {
        return Ok(());
    };
    // A mailbox is linked, or the mail plugin reads one.
    let linked = reader.serves_mail() || parts.connections_tool.known().iter().any(|c| c.connected);
    match mail.correction(claim, lang, linked) {
        Some(correction) => emit(events, cancel, EngineEvent::TextDelta(correction)).await,
        None => Ok(()),
    }
}

/// What the turn's last request is made of: the conversation, what it was
/// bounded by, then what the turn's steps did, `(mail, acted, waiting)`
/// included: `waiting` is what the plugins wrote and is still to be said.
struct Last<'a>(
    ChatRequest,
    Vec<usize>,
    prompt::PromptBudget,
    Repeats,
    Retry,
    (MailWork, bool, Option<String>),
    CallReader<'a>,
);

/// After twelve steps, or a call repeated for nothing, the model says what it
/// did and what is left, without tools; returns the tokens it used. After a
/// repetition, what it says stays held to what the turn's answers are held to
/// (`Retry::last_step`). Plugins' words still waiting end the turn instead.
async fn wrap_up(
    parts: &Parts,
    last: Last<'_>,
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Option<TokenUsage>, Stop> {
    let Last(mut request, mut history_turns, budget, repeats, mut retry, did, reader) = last;
    let (mail, acted, waiting) = did;
    if let Some(words) = waiting {
        ending::say_words(words, false, cancel, events).await?;
        return Ok(None);
    }
    request.messages.push(repeats.last_ask());
    request.tools.clear();
    // No tool is sent with this one.
    prompt::bound(&mut request.messages, &mut history_turns, budget);
    let guard = repeats.stuck().then(|| retry.last_step(acted)).flatten();
    let held = guard.is_some();
    // An open step is never cut.
    let step = guard.unwrap_or_else(StepText::open);
    let answered = answer(parts, &request, step, cancel, events).await?;
    let Answer::Given { text, finish, said } = answered else {
        if !held {
            return Err(Stop::Failed("the wrap-up was cut".to_owned()));
        }
        let next = retry.after_cut();
        finish_no_calls(next, &retry, lang, cancel, events).await?;
        return Ok(None);
    };
    if finish.reason == FinishReason::Length {
        ending::say_cut(lang, cancel, events).await?;
    } else {
        let next = if held {
            retry.after_answer(&text, request.thinking, false, said)
        } else if repeats.stuck() && retry.claims_unbacked(&text) {
            Next::SayNotDone { after_text: said }
        } else {
            Next::Finish
        };
        if next == Next::Finish {
            correct_mail(parts, &text, mail, lang, cancel, events, &reader).await?;
        } else {
            finish_no_calls(next, &retry, lang, cancel, events).await?;
        }
    }
    Ok(finish.usage)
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
