//! One answer's plan: its calls reviewed together by the gate, then the
//! allowed ones run in order, their results given to the model. The loop
//! and a plugin surface's action (`action.rs`) both run a plan through here.

use jarvis_protocol::{
    ChatMessage, EngineEvent, ToolCall, ToolContent, ToolOutcome, ToolResult, Turn,
};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::super::calls::{USER_REFUSED, refused_result, result_text};
use super::super::ports::{PlanFacts, Reviewed, Verdict};
use super::super::seen;
use super::deferred::Deferred;
use super::exact::PlanWords;
use super::execute::execute;
use super::mail::MailWork;
use super::parts::Parts;
use super::repeat;
use super::stop::{Stop, emit, race};
use crate::account_tool;
use crate::plugins_tool;
use crate::quiet_tool::{self, Quiet};
use crate::settings_tool;

/// The turn a plan runs in, and the tools it may load.
#[derive(Clone, Copy)]
pub(super) struct Within<'a> {
    pub(super) turn: &'a Turn,
    pub(super) deferred: &'a Deferred,
}

impl<'a> Within<'a> {
    pub(super) const fn new(turn: &'a Turn, deferred: &'a Deferred) -> Self {
        Self { turn, deferred }
    }
}

/// What became of a plan's calls: the most that one of them reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PlanEnd {
    /// It held none: each waits for its tool to load.
    Empty,
    /// None ran: a rule refused them all.
    Refused,
    /// None ran, and the user refused one at least.
    UserRefused,
    /// At least one ran, and none succeeded.
    Failed,
    /// At least one succeeded.
    Ran,
}

/// How the calls of the turn went: the worst of them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Calls {
    /// None ran yet.
    #[default]
    NoneRan,
    /// Each one succeeded.
    AllDone,
    /// One failed, or was refused or set aside.
    NotAllDone,
}

impl Calls {
    /// How one call with `outcome` went.
    fn of(outcome: ToolOutcome) -> Self {
        if outcome == ToolOutcome::Done {
            Self::AllDone
        } else {
            Self::NotAllDone
        }
    }
}

/// What running one plan changes for the rest of the turn.
pub(super) struct PlanOutcome {
    pub(super) end: PlanEnd,
    pub(super) calls: Calls,
    pub(super) quiet: Option<Quiet>,
    /// Whether the plugins or the connections give new tools: the loop reads
    /// them again.
    pub(super) tools_joined: bool,
    /// Whether a call that may change something ran.
    pub(super) changed: bool,
    /// The most its successful calls did for a mail.
    pub(super) mail: MailWork,
    /// The calls that succeeded, by the model's id, each with the digest of
    /// its result (`repeat.rs`).
    pub(super) done: Vec<(String, u64)>,
    /// What the plugins wrote for the user (ADR-0166).
    pub(super) words: PlanWords,
}

impl PlanOutcome {
    /// The outcome of a plan that holds no call.
    fn empty() -> Self {
        Self {
            end: PlanEnd::Empty,
            calls: Calls::NoneRan,
            quiet: None,
            tools_joined: false,
            changed: false,
            mail: MailWork::Nothing,
            done: Vec::new(),
            words: PlanWords::default(),
        }
    }
}

/// Records that `call` never ran, for `reason`: kept in the turn, so the
/// history and a snapshot show it refused. It never started, so no `tool_use`
/// goes out. A reviewed call carries the summary the gate filled.
async fn refuse(
    call: &ToolCall,
    reason: &str,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<ToolResult, Stop> {
    emit(events, cancel, EngineEvent::ToolRefused(call.clone())).await?;
    Ok(refused_result(&call.id, reason))
}

/// How two calls of one plan end the turn: a stop wins over a pause.
fn stronger(one: Option<Quiet>, other: Option<Quiet>) -> Option<Quiet> {
    match (one, other) {
        (Some(Quiet::Stop), _) | (_, Some(Quiet::Stop)) => Some(Quiet::Stop),
        (Some(Quiet::Pause), _) | (_, Some(Quiet::Pause)) => Some(Quiet::Pause),
        (None, None) => None,
    }
}

/// The message that gives the model `images`, if any: chat tool messages
/// carry text only, so images follow as a user message.
fn images_message(images: Vec<ToolContent>) -> Option<ChatMessage> {
    (!images.is_empty()).then(|| {
        let mut parts = vec![ToolContent::Text {
            text: "Images returned by the tools above:".to_owned(),
        }];
        parts.extend(images);
        ChatMessage::User(parts)
    })
}

/// Why a call the gate gave no verdict on does not run.
const NOT_REVIEWED: &str = "the call was not reviewed";

/// The images of `result`, copied for the model.
fn images_of(result: &ToolResult) -> impl Iterator<Item = ToolContent> {
    let parts = result.content.iter();
    parts
        .filter(|part| matches!(part, ToolContent::Image { .. }))
        .cloned()
}

/// Has the calls of one answer reviewed together, then runs the allowed
/// ones in order, one at a time, and gives every result to the model. A
/// call whose result is text from outside joins `untrusted_sources`, which
/// the next steps' plans carry. Returns how an allowed `listen.pause` or
/// `turn.stop` ends the turn, and whether new tools joined
/// (`plugins.enable`, `connections.link`).
pub(super) async fn run_plan(
    parts: &Parts,
    Within { turn, deferred }: Within<'_>,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &mut Vec<ChatMessage>,
    untrusted_sources: &mut Vec<String>,
) -> Result<PlanOutcome, Stop> {
    // Every call of the answer waits for its tool to load: no plan to review.
    if calls.is_empty() {
        return Ok(PlanOutcome::empty());
    }
    let turn_id = &turn.id;
    let mut end = PlanEnd::Refused;
    let mut ran = Calls::NoneRan;
    let mut quiet = None;
    let mut tools_joined = false;
    let mut changed = false;
    let mut mail = MailWork::default();
    let plan: Vec<ToolCall> = calls.iter().map(|(_, call)| call.clone()).collect();
    let settings_now = settings_tool::current_values(&parts.settings, &plan);
    let plugins_off = parts.plugins_tool.left_off(&plan);
    let named = seen::names(&*parts.gate, &plan, messages);
    let facts = PlanFacts {
        lang: turn.lang,
        untrusted_sources,
        settings_now: &settings_now,
        plugins_off: &plugins_off,
        named: &named,
    };
    let reviewed = race(cancel, parts.gate.review(turn_id, plan, &facts, cancel)).await?;

    let (mut images, mut done, mut words) = (Vec::new(), Vec::new(), PlanWords::default());
    for (model_id, call) in calls {
        let review = reviewed.iter().find(|review| review.call.id == call.id);
        let (mut result, duration) = match review {
            Some(Reviewed {
                call: allowed,
                verdict: Verdict::Allow,
            }) => {
                changed |= !parts.gate.changes_nothing(allowed);
                emit(events, cancel, EngineEvent::ToolUse(allowed.clone())).await?;
                if let Some(wait) = parts.gate.slow(allowed, turn.lang) {
                    emit(events, cancel, EngineEvent::ToolSlow(wait)).await?;
                }
                // Timed here, where the tool runs: the events reach the bus
                // when the orchestrator reads them, a call and its result
                // possibly together.
                let started = Instant::now();
                let result = execute(parts, deferred, turn, allowed, cancel, events)
                    .await
                    .ok_or(Stop::Interrupted)?;
                let duration = started.elapsed();
                quiet = stronger(quiet, quiet_tool::quiet(allowed));
                end = end.max(PlanEnd::Failed);
                if result.outcome == ToolOutcome::Done {
                    end = PlanEnd::Ran;
                    tools_joined |=
                        plugins_tool::is_enable(allowed) || account_tool::is_link(allowed);
                    mail = mail.max(MailWork::of(allowed));
                }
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
            }) => (refuse(refused, reason, cancel, events).await?, None),
            Some(Reviewed {
                call: refused,
                verdict: Verdict::UserRefused,
            }) => {
                end = end.max(PlanEnd::UserRefused);
                (refuse(refused, USER_REFUSED, cancel, events).await?, None)
            }
            // Never run a call the gate did not see, and let the turn show
            // why.
            None => (refuse(&call, NOT_REVIEWED, cancel, events).await?, None),
        };
        let name = named.get(&call.id).or_else(|| plugins_off.get(&call.id));
        // The model never reads it: it is the user's, whatever the answer says.
        result.receipt = parts.gate.receipt(
            review.map_or(&call, |review| &review.call),
            result.outcome,
            name.map(String::as_str),
            turn.lang,
        );
        ran = ran.max(Calls::of(result.outcome));
        words.take(&*parts.gate, &call, &mut result, turn.lang);
        let text = result_text(&result);
        done.extend(repeat::succeeded(&model_id, &result, &text));
        images.extend(images_of(&result));
        // The result moves into its event: only its images were copied.
        emit(events, cancel, EngineEvent::ToolResult { result, duration }).await?;
        messages.push(ChatMessage::Tool {
            call_id: model_id,
            text,
        });
    }
    messages.extend(images_message(images));
    Ok(PlanOutcome {
        end,
        calls: ran,
        quiet,
        tools_joined,
        changed,
        mail,
        done,
        words,
    })
}
