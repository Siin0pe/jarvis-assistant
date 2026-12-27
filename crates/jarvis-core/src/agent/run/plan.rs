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
use super::long_file::Reading;
use super::mail::MailWork;
use super::parts::Parts;
use super::repeat;
use super::stop::{Stop, emit, race};
use crate::account_tool;
use crate::plugins_tool;
use crate::quiet_tool::{self, Quiet};
use crate::settings_tool;

/// The turn a plan runs in, and the tools it may load.
pub(super) struct Within<'a> {
    pub(super) turn: &'a Turn,
    pub(super) deferred: &'a Deferred,
    /// Reads the long files whole for the model; `None` when no model reads
    /// the results.
    pub(super) reading: Option<&'a mut Reading>,
}

impl<'a> Within<'a> {
    /// For a plan whose results the model reads.
    pub(super) const fn new(
        turn: &'a Turn,
        deferred: &'a Deferred,
        reading: &'a mut Reading,
    ) -> Self {
        Self {
            turn,
            deferred,
            reading: Some(reading),
        }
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

/// What the model reads of one call.
pub(super) struct CallAnswer {
    /// The model's id for the call.
    call_id: String,
    text: String,
    /// The images of the result, which `text` announces.
    images: Vec<ToolContent>,
    /// Whether the call succeeded and gave nothing but images.
    images_alone: bool,
}

impl CallAnswer {
    fn of(call_id: String, result: &ToolResult) -> Self {
        let is_image = |part: &&ToolContent| matches!(part, ToolContent::Image { .. });
        // The result itself goes to the HUD: only its images are copied.
        let images: Vec<_> = result.content.iter().filter(is_image).cloned().collect();
        Self {
            call_id,
            text: result_text(result),
            images_alone: result.outcome == ToolOutcome::Done
                && !images.is_empty()
                && images.len() == result.content.len(),
            images,
        }
    }

    /// The images, when the call gave nothing else; the whole answer
    /// otherwise.
    pub(super) fn into_images(self) -> Result<Vec<ToolContent>, Self> {
        if self.images_alone {
            Ok(self.images)
        } else {
            Err(self)
        }
    }
}

/// Gives the model `answers`: a tool message each, then their images.
pub(super) fn push_answers(
    messages: &mut Vec<ChatMessage>,
    answers: impl IntoIterator<Item = CallAnswer>,
) {
    let mut images = Vec::new();
    for answer in answers {
        images.extend(answer.images);
        messages.push(ChatMessage::Tool {
            call_id: answer.call_id,
            text: answer.text,
        });
    }
    messages.extend(images_message(images));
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

/// Runs the calls of one answer ([`run_calls`]) and gives every result to the
/// model.
pub(super) async fn run_plan(
    parts: &Parts,
    within: Within<'_>,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &mut Vec<ChatMessage>,
    untrusted_sources: &mut Vec<String>,
) -> Result<PlanOutcome, Stop> {
    let (outcome, answers) = run_calls(
        parts,
        within,
        calls,
        cancel,
        events,
        messages,
        untrusted_sources,
    )
    .await?;
    push_answers(messages, answers);
    Ok(outcome)
}

/// Runs `call`, which the gate allowed, and says that it starts; what it read
/// of a long file is made to fit the request (`reading`).
async fn run_allowed(
    parts: &Parts,
    deferred: &Deferred,
    turn: &Turn,
    call: &ToolCall,
    reading: Option<&mut Reading>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<ToolResult, Stop> {
    emit(events, cancel, EngineEvent::ToolUse(call.clone())).await?;
    if let Some(wait) = parts.gate.slow(call, turn.lang) {
        emit(events, cancel, EngineEvent::ToolSlow(wait)).await?;
    }
    let mut result = execute(parts, deferred, turn, call, cancel, events)
        .await
        .ok_or(Stop::Interrupted)?;
    if let Some(reading) = reading {
        reading
            .fit(parts, call, &mut result, cancel, events)
            .await?;
    }
    Ok(result)
}

/// Has `calls` reviewed together, then runs the allowed ones in order, one at
/// a time, and returns what the model reads of each, in the same order. A
/// call whose result is text from outside joins `untrusted_sources`, which
/// the next steps' plans carry. Returns how an allowed `listen.pause` or
/// `turn.stop` ends the turn, and whether new tools joined
/// (`plugins.enable`, `connections.link`).
pub(super) async fn run_calls(
    parts: &Parts,
    Within {
        turn,
        deferred,
        mut reading,
    }: Within<'_>,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &[ChatMessage],
    untrusted_sources: &mut Vec<String>,
) -> Result<(PlanOutcome, Vec<CallAnswer>), Stop> {
    // Every call of the answer waits for its tool to load: no plan to review.
    if calls.is_empty() {
        return Ok((PlanOutcome::empty(), Vec::new()));
    }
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
    let reviewed = race(cancel, parts.gate.review(&turn.id, plan, &facts, cancel)).await?;

    if let Some(reading) = &mut reading {
        let files = reviewed.iter().filter(|review| {
            matches!(review.verdict, Verdict::Allow)
                && parts.gate.reads_file(&review.call).is_some()
        });
        reading.expect(files.count());
    }
    let (mut done, mut words) = (Vec::new(), PlanWords::default());
    let mut answers = Vec::with_capacity(calls.len());
    for (model_id, call) in calls {
        let (mut result, duration) = match reviewed.iter().find(|one| one.call.id == call.id) {
            Some(Reviewed {
                call: allowed,
                verdict: Verdict::Allow,
            }) => {
                changed |= !parts.gate.changes_nothing(allowed);
                // Timed here, where the tool runs: the events reach the bus
                // when the orchestrator reads them, a call and its result
                // possibly together.
                let started = Instant::now();
                let reading = reading.as_deref_mut();
                let result =
                    run_allowed(parts, deferred, turn, allowed, reading, cancel, events).await?;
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
        ran = ran.max(Calls::of(result.outcome));
        words.take(&*parts.gate, &call, &mut result, turn.lang);
        let answer = CallAnswer::of(model_id, &result);
        done.extend(repeat::succeeded(&answer.call_id, &result, &answer.text));
        answers.push(answer);
        emit(events, cancel, EngineEvent::ToolResult { result, duration }).await?;
    }
    let outcome = PlanOutcome {
        end,
        calls: ran,
        quiet,
        tools_joined,
        changed,
        mail,
        done,
        words,
    };
    Ok((outcome, answers))
}
