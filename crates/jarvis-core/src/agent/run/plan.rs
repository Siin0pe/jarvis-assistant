//! One answer's plan: its calls reviewed together by the gate, then the
//! allowed ones run—adjacent reads together in the turn's task, every other
//! call one at a time as a barrier (ADR-0168)—with results published and
//! given to the model in call order. The loop and a plugin surface's action
//! (`action.rs`) both run a plan through here.

use std::collections::HashMap;
use std::time::Duration;

use futures::future::try_join_all;
use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, CORE_PLUGIN, ChatMessage, Decision, EngineEvent, SaidTurn, ToolCall,
    ToolCallId, ToolContent, ToolOutcome, ToolResult, Turn,
};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::super::calls::{USER_REFUSED, refused_result, result_text};
use super::super::given;
use super::super::ports::{PlanFacts, PlanGate, Reviewed, Verdict};
use super::super::said;
use super::super::tool_ids;
use super::deferred::Deferred;
use super::exact::PlanWords;
use super::execute::{Heard, execute};
use super::long_file::Reading;
use super::mail::MailWork;
use super::parts::Parts;
use super::repeat;
use super::seen::Seen;
use super::stop::{Stop, emit, race};
use crate::account_tool;
use crate::connections_tool;
use crate::plugins_tool;
use crate::quiet_tool::{self, Quiet};
use crate::settings_tool;

/// The turn a plan runs in, the tools it may load, what reads its long files
/// (`None` for a plugin surface's action, whose result the model does not
/// read), and the calls using an identifier read only in an earlier request.
pub(super) struct Within<'a> {
    pub(super) turn: &'a Turn,
    pub(super) deferred: &'a Deferred,
    pub(super) reading: Option<&'a mut Reading>,
    pub(super) earlier_ids: &'a [ToolCallId],
}

impl<'a> Within<'a> {
    pub(super) const fn new(
        turn: &'a Turn,
        deferred: &'a Deferred,
        reading: &'a mut Reading,
        earlier_ids: &'a [ToolCallId],
    ) -> Self {
        Self {
            turn,
            deferred,
            reading: Some(reading),
            earlier_ids,
        }
    }
}

/// Borrowed handles shared by every step of one plan.
#[derive(Clone, Copy)]
struct RunCtx<'a> {
    parts: &'a Parts,
    turn: &'a Turn,
    deferred: &'a Deferred,
    cancel: &'a CancellationToken,
    events: &'a mpsc::Sender<EngineEvent>,
    /// What the turn last called the object a call names by its id alone.
    named: &'a HashMap<ToolCallId, String>,
    /// The plugin that « plugins.enable » turns on, by call.
    plugins_off: &'a HashMap<ToolCallId, String>,
    /// What the user said, for tools declaring `hearsRequest` (ADR-0182,
    /// ADR-0191).
    said: &'a [SaidTurn],
}

/// What became of a plan's calls: the most that one of them reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PlanEnd {
    /// It held none, each waiting for its tool to load, or their server ran
    /// nothing of them.
    Empty,
    /// None ran: a rule refused them all.
    Refused,
    /// None ran, and the user refused one at least.
    UserRefused,
    /// None ran: the user said « not now » to linking an account, the only
    /// call the card asked about.
    NotNow,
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

/// Whether a turn's calls changed something the user has, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(super) enum Changed {
    /// None ran but those that only read.
    #[default]
    Nothing,
    /// One that may change something failed, or only looked something up in an
    /// online account: a second try could run it twice.
    Maybe,
    /// One succeeded.
    Something,
}

impl Changed {
    /// What `ran`, a `call` that may change something, did.
    fn of(gate: &dyn PlanGate, call: &ToolCall, ran: &Ran) -> Self {
        if ran.unrun {
            Self::Nothing
        } else if ran.result.outcome == ToolOutcome::Done && !gate.looks_up(call) {
            Self::Something
        } else {
            Self::Maybe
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
    /// What its calls changed.
    pub(super) changed: Changed,
    /// The most its successful calls did for a mail.
    pub(super) mail: MailWork,
    /// The calls that succeeded, by the model's id, each with the digest of
    /// its result (`repeat.rs`).
    pub(super) done: Vec<(String, u64)>,
    /// What the plugins wrote for the user (ADR-0166).
    pub(super) words: PlanWords,
}

impl PlanOutcome {
    /// Whether an answer with calls left to run or, `loading`, to load backs a
    /// claim of an action: one its server ran nothing of does not, as one
    /// refused before the plan (ADR-0182).
    pub(super) fn backs_claim(&self, loading: bool) -> bool {
        loading || self.end != PlanEnd::Empty
    }

    /// The outcome of a plan that holds no call.
    fn empty() -> Self {
        Self {
            end: PlanEnd::Empty,
            calls: Calls::NoneRan,
            quiet: None,
            tools_joined: false,
            changed: Changed::Nothing,
            mail: MailWork::Nothing,
            done: Vec::new(),
            words: PlanWords::default(),
        }
    }
}

/// One allowed call ready to run, with the id the model gave it.
struct AllowedCall {
    model_id: String,
    call: ToolCall,
}

/// Why a call of the plan did not run.
enum Refusal {
    /// Refused by a rule, or left out of the gate's answer.
    Rule(String),
    /// The user said « non » on the card.
    User,
}

/// One call the gate refused or left out, never run.
struct RefusedCall {
    model_id: String,
    call: ToolCall,
    reason: Refusal,
}

/// One sequential unit of a plan (ADR-0168): adjacent allowed reads run
/// together; any change, core tool, unknown effect or refused call stands
/// alone as a barrier.
enum PlanStep {
    /// One or more adjacent allowed reads (`PlanGate::changes_nothing`).
    Reads(Vec<AllowedCall>),
    /// One allowed call that may change something, is a core tool, or has an
    /// unknown effect.
    Change(AllowedCall),
    /// One call refused by a rule, the user, or left out of the gate's answer.
    Refused(RefusedCall),
}

/// Whether the card of the plan asked for an account alone: its « non » reads
/// « Pas maintenant » (`PermissionRequest::links`). The calls that needed no
/// validation are refused with it.
fn asks_an_account_alone(reviewed: &[Reviewed]) -> bool {
    let mut asked = reviewed
        .iter()
        .filter(|one| one.call.decision == Some(Decision::Ask));
    matches!((asked.next(), asked.next()), (Some(one), None) if account_tool::is_link(&one.call))
}

/// Groups the reviewed calls of a plan into sequential steps: adjacent
/// allowed reads join one [`PlanStep::Reads`] batch, and every other call
/// stands alone as a barrier.
fn partition(
    gate: &dyn PlanGate,
    calls: Vec<(String, ToolCall)>,
    mut reviewed: Vec<Reviewed>,
) -> Vec<PlanStep> {
    let mut steps: Vec<PlanStep> = Vec::with_capacity(calls.len());
    for (model_id, call) in calls {
        let entry = reviewed
            .iter()
            .position(|one| one.call.id == call.id)
            .map(|index| reviewed.swap_remove(index));
        match entry {
            Some(Reviewed {
                call: allowed,
                verdict: Verdict::Allow,
            }) => {
                if gate.changes_nothing(&allowed) {
                    let allowed = AllowedCall {
                        model_id,
                        call: allowed,
                    };
                    if let Some(PlanStep::Reads(batch)) = steps.last_mut() {
                        batch.push(allowed);
                    } else {
                        steps.push(PlanStep::Reads(vec![allowed]));
                    }
                } else {
                    steps.push(PlanStep::Change(AllowedCall {
                        model_id,
                        call: allowed,
                    }));
                }
            }
            Some(Reviewed {
                call: refused,
                verdict: Verdict::Refuse { reason },
            }) => steps.push(PlanStep::Refused(RefusedCall {
                model_id,
                call: refused,
                reason: Refusal::Rule(reason),
            })),
            Some(Reviewed {
                call: refused,
                verdict: Verdict::UserRefused,
            }) => steps.push(PlanStep::Refused(RefusedCall {
                model_id,
                call: refused,
                reason: Refusal::User,
            })),
            // Never run a call the gate did not see, and let the turn show
            // why.
            None => steps.push(PlanStep::Refused(RefusedCall {
                model_id,
                call,
                reason: Refusal::Rule("the call was not reviewed".to_owned()),
            })),
        }
    }
    steps
}

/// State accumulated as a plan's steps complete, in call order.
struct PlanState<'a> {
    end: PlanEnd,
    ran: Calls,
    quiet: Option<Quiet>,
    tools_joined: bool,
    changed: Changed,
    mail: MailWork,
    answers: Vec<CallAnswer>,
    done: Vec<(String, u64)>,
    words: PlanWords,
    seen: &'a mut Seen,
    reading: Option<&'a mut Reading>,
}

impl<'a> PlanState<'a> {
    fn new(seen: &'a mut Seen, reading: Option<&'a mut Reading>) -> Self {
        Self {
            end: PlanEnd::Empty,
            ran: Calls::NoneRan,
            quiet: None,
            tools_joined: false,
            changed: Changed::Nothing,
            mail: MailWork::default(),
            answers: Vec::new(),
            done: Vec::new(),
            words: PlanWords::default(),
            seen,
            reading,
        }
    }

    /// Records the result of one allowed call that ran, in call order: a long
    /// file is read in parts here, one at a time, so that the files of a plan
    /// share the request's room in that order. Its call lasts until then.
    async fn record_ran(
        &mut self,
        ctx: RunCtx<'_>,
        ran_call: AllowedCall,
        Ran {
            mut result,
            mut duration,
            unrun,
        }: Ran,
    ) -> Result<(), Stop> {
        let AllowedCall { model_id, call } = ran_call;
        if let Some(reading) = &mut self.reading {
            let started = Instant::now();
            reading
                .fit(ctx.parts, &call, &mut result, ctx.cancel, ctx.events)
                .await?;
            duration += started.elapsed();
        }
        self.quiet = stronger(self.quiet, quiet_tool::quiet(&call));
        // One its server ran nothing of leaves the plan as if it held it not.
        if !unrun {
            self.end = self.end.max(PlanEnd::Failed);
        }
        if result.outcome == ToolOutcome::Done {
            self.end = PlanEnd::Ran;
            self.tools_joined |= plugins_tool::is_enable(&call)
                || account_tool::is_link(&call)
                || connections_tool::is_add(&call);
            let declared = ctx.parts.gate.mail(&call.plugin_id, &call.tool);
            self.mail = self.mail.max(MailWork::of(&call, declared));
        }
        // Read by the model from here on, whatever it says.
        if ctx.parts.gate.untrusted_output(&call)
            && !self.seen.untrusted_sources.contains(&call.tool)
        {
            self.seen.untrusted_sources.push(call.tool.clone());
        }
        self.record_result(ctx, model_id, &call, result, Some(duration))
            .await
    }

    /// Records one refused call and publishes its refused result.
    async fn record_refused(&mut self, ctx: RunCtx<'_>, refused: RefusedCall) -> Result<(), Stop> {
        let RefusedCall {
            model_id,
            call,
            reason,
        } = refused;
        self.end = self.end.max(PlanEnd::Refused);
        let reason = match &reason {
            Refusal::Rule(reason) => reason.as_str(),
            Refusal::User => {
                self.end = self.end.max(PlanEnd::UserRefused);
                USER_REFUSED
            }
        };
        let result = refuse(&call, reason, ctx.cancel, ctx.events).await?;
        self.record_result(ctx, model_id, &call, result, None).await
    }

    /// Writes the call's receipt (ADR-0132), emits `ToolResult` and keeps what
    /// the model reads of the call.
    async fn record_result(
        &mut self,
        ctx: RunCtx<'_>,
        model_id: String,
        call: &ToolCall,
        mut result: ToolResult,
        duration: Option<Duration>,
    ) -> Result<(), Stop> {
        // The result leaves the core without its names: the cards and receipts
        // read them, the HUD and the history do not (ADR-0112). Successful
        // built-in plugin calls with trusted output also keep them in memory
        // so later turns can replay `{id: name}` (ADR-0184).
        if let Some(names) = result.names.take() {
            if result.outcome == ToolOutcome::Done && trusted_plugin_output(&*ctx.parts.gate, call)
            {
                // `seen.names` keeps the turn-local copy; `names` moves into
                // `call_names` for replay in later turns.
                for (id, name) in &names {
                    self.seen
                        .names
                        .record(&call.plugin_id, id.clone(), name.clone());
                }
                ctx.parts.call_names.lock().record(call.id.clone(), names);
            } else {
                for (id, name) in names {
                    self.seen.names.record(&call.plugin_id, id, name);
                }
            }
        }
        let name = ctx.named.get(&call.id);
        let name = name.or_else(|| ctx.plugins_off.get(&call.id));
        // The model never reads it: it is the user's, whatever the answer says.
        result.receipt = ctx.parts.gate.receipt(
            call,
            result.outcome,
            name.map(String::as_str),
            ctx.turn.lang,
        );
        self.ran = self.ran.max(Calls::of(result.outcome));
        self.words
            .take(&*ctx.parts.gate, call, &mut result, ctx.turn.lang);
        let answer = CallAnswer::of(model_id, &result);
        self.done
            .extend(repeat::succeeded(&answer.call_id, &result, &answer.text));
        self.answers.push(answer);
        // The result moves into its event: only its images were copied.
        emit(
            ctx.events,
            ctx.cancel,
            EngineEvent::ToolResult { result, duration },
        )
        .await
    }

    fn finish(self) -> (PlanOutcome, Vec<CallAnswer>) {
        let outcome = PlanOutcome {
            end: self.end,
            calls: self.ran,
            quiet: self.quiet,
            tools_joined: self.tools_joined,
            changed: self.changed,
            mail: self.mail,
            done: self.done,
            words: self.words,
        };
        (outcome, self.answers)
    }
}

/// Whether `call` is from a built-in plugin with trusted output, whose
/// `{id: name}` pairs may be replayed in later turns (ADR-0166, ADR-0184).
fn trusted_plugin_output(gate: &dyn PlanGate, call: &ToolCall) -> bool {
    let owner = call.plugin_id.as_str();
    owner != CORE_PLUGIN
        && !owner.starts_with(CONNECTION_OWNER_PREFIX)
        && !gate.untrusted_output(call)
}

/// Publishes that `call` starts (`ToolUse`) and its slow-tool notice when its
/// manifest declares one (`ToolSlow`).
async fn announce_start(ctx: RunCtx<'_>, call: &ToolCall) -> Result<(), Stop> {
    // Cloned so the caller keeps `call` for execution and post-execution recording.
    emit(ctx.events, ctx.cancel, EngineEvent::ToolUse(call.clone())).await?;
    if let Some(text) = ctx.parts.gate.slow(call, ctx.turn.lang) {
        emit(
            ctx.events,
            ctx.cancel,
            EngineEvent::ToolSlow {
                // Shared with `call`, which stays owned by the caller until recorded.
                call_id: call.id.clone(),
                text,
            },
        )
        .await?;
    }
    Ok(())
}

/// What came of one allowed call: its result, how long it took, and whether
/// its server ran nothing of it.
struct Ran {
    result: ToolResult,
    duration: Duration,
    unrun: bool,
}

/// Runs one allowed call in the turn's task.
async fn run_call(ctx: RunCtx<'_>, call: &ToolCall) -> Result<Ran, Stop> {
    // Timed here, where the tool runs: the events reach the bus when the
    // orchestrator reads them, a call and its result possibly together.
    let started = Instant::now();
    let mut heard = Heard {
        said: ctx.said,
        unrun: false,
    };
    let result = execute(
        ctx.parts,
        ctx.deferred,
        ctx.turn,
        call,
        &mut heard,
        ctx.cancel,
        ctx.events,
    )
    .await
    .ok_or(Stop::Interrupted)?;
    Ok(Ran {
        result,
        duration: started.elapsed(),
        unrun: heard.unrun,
    })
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
        // The result itself goes to the HUD: only its images are copied.
        let images: Vec<ToolContent> = result
            .content
            .iter()
            .filter(|part| matches!(part, ToolContent::Image { .. }))
            .cloned()
            .collect();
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

/// Runs the calls of one answer ([`run_calls`]) and gives every result to the
/// model, in call order.
pub(super) async fn run_plan(
    parts: &Parts,
    within: Within<'_>,
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    messages: &mut Vec<ChatMessage>,
    seen: &mut Seen,
) -> Result<PlanOutcome, Stop> {
    let said = said::for_calls(&*parts.gate, &calls, messages);
    let (outcome, answers) = run_calls(parts, within, &said, calls, cancel, events, seen).await?;
    push_answers(messages, answers);
    Ok(outcome)
}

/// Has `calls` reviewed together, then runs the allowed ones—adjacent reads
/// together in the turn's task, changes and core or unknown tools one at a
/// time as barriers (ADR-0168)—and returns what the model reads of each, in
/// call order. A call whose result is text from outside joins the turn's
/// `untrusted_sources` in that same order, and a result's names join its
/// names, which the next steps' plans carry. Returns how an allowed
/// `listen.pause` or `turn.stop` ends the turn, and whether new tools joined
/// (`plugins.enable`, `connections.link`, a connection added).
pub(super) async fn run_calls(
    parts: &Parts,
    Within {
        turn,
        deferred,
        mut reading,
        earlier_ids,
    }: Within<'_>,
    said: &[SaidTurn],
    calls: Vec<(String, ToolCall)>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
    seen: &mut Seen,
) -> Result<(PlanOutcome, Vec<CallAnswer>), Stop> {
    // Every call of the answer waits for its tool to load: no plan to review.
    if calls.is_empty() {
        return Ok((PlanOutcome::empty(), Vec::new()));
    }
    // Cloned for `gate.review`, which takes ownership while `calls` keeps any
    // call the gate leaves out of its answer.
    let plan: Vec<ToolCall> = calls.iter().map(|(_, call)| call.clone()).collect();
    let settings_now = settings_tool::current_values(&parts.settings, &plan);
    let plugins_off = parts.plugins_tool.left_off(&plan, turn.lang);
    let mut named = tool_ids::names(&*parts.gate, &plan, &seen.names);
    let still_on = parts.plugins_tool.still_on(&plan, turn.lang);
    let found = parts.connections_tool.found(&turn.id);
    let facts = PlanFacts {
        lang: turn.lang,
        untrusted_sources: &seen.untrusted_sources,
        settings_now: &settings_now,
        plugins_off: &plugins_off,
        named: &named,
        earlier_ids,
        found: &found,
    };
    let reviewed = race(cancel, parts.gate.review(&turn.id, plan, &facts, cancel)).await?;
    if let Some(reading) = &mut reading {
        let files = reviewed.iter().filter(|one| {
            matches!(one.verdict, Verdict::Allow) && parts.gate.reads_file(&one.call).is_some()
        });
        reading.expect(files.count());
    }
    let account_card = asks_an_account_alone(&reviewed);
    // Only for the receipts: the gate has already reviewed the plan.
    named.extend(still_on);

    let ctx = RunCtx {
        parts,
        turn,
        deferred,
        cancel,
        events,
        named: &named,
        plugins_off: &plugins_off,
        said,
    };
    let mut state = PlanState::new(seen, reading);
    for step in partition(&*parts.gate, calls, reviewed) {
        match step {
            PlanStep::Reads(reads) => {
                for read in &reads {
                    announce_start(ctx, &read.call).await?;
                }
                let finished =
                    try_join_all(reads.iter().map(|read| run_call(ctx, &read.call))).await?;
                // A cancel may have fired right as the last read completed.
                if cancel.is_cancelled() {
                    return Err(Stop::Interrupted);
                }
                for (read, ran) in reads.into_iter().zip(finished) {
                    state.record_ran(ctx, read, ran).await?;
                }
            }
            PlanStep::Change(change) => {
                if connections_tool::is_find(&change.call)
                    && !state.seen.untrusted_sources.is_empty()
                {
                    state.changed = state.changed.max(Changed::Maybe);
                    state
                        .record_refused(
                            ctx,
                            RefusedCall {
                                model_id: change.model_id,
                                call: change.call,
                                reason: Refusal::Rule(given::FIND_AFTER_UNTRUSTED.to_owned()),
                            },
                        )
                        .await?;
                    continue;
                }
                announce_start(ctx, &change.call).await?;
                let ran = run_call(ctx, &change.call).await?;
                let changed = Changed::of(&*parts.gate, &change.call, &ran);
                state.changed = state.changed.max(changed);
                state.record_ran(ctx, change, ran).await?;
            }
            PlanStep::Refused(refused) => {
                state.record_refused(ctx, refused).await?;
            }
        }
    }
    let (mut outcome, answers) = state.finish();
    if account_card && outcome.end == PlanEnd::UserRefused {
        outcome.end = PlanEnd::NotNow;
    }
    Ok((outcome, answers))
}
