//! The gate as the agent loop sees it ([`PlanGate`]): a plan reviewed,
//! announced and asked, a read let run unseen, and the plugins' tools
//! learnt and forgotten.

use std::convert::Infallible;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, CallCard, CallObject, CallRefusal, CardField, CardFieldKind, Decision,
    Event, Lang, MailUse, McpSession, ObjectKind, ObjectTool, PlanId, PlannedCall, PluginId,
    Prepared, ToolCall, ToolCallId, ToolOutcome, ToolPlan, ToolPolicy, ToolRules, TurnId,
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::assess::{self, Assessed};
use super::spoken::announcement;
use super::state::State;
use super::{
    PermissionGate, connections_card, named_card, plugins_card, sending_card, session_card,
    settings_card, untrusted,
};
use crate::account_tool;
use crate::agent::{PlanFacts, PlanGate, Reviewed, TOOL_TIMEOUT, Verdict};
use crate::messages;

/// Whether a call names recipients its card shows or its tool sends mail to.
fn keeps_recipients(state: &State, call: &ToolCall) -> bool {
    state.policy(call).is_some_and(|rules| {
        rules.mail == Some(MailUse::Sends)
            || rules
                .card
                .iter()
                .any(|field| field.kind == CardFieldKind::People)
    })
}

/// What the model reads when such a deletion is off. `switch`: the name, as
/// the HUD shows it, of the switch that blocks it; `None` after text from
/// outside, which may be what asks for the deletion: Jarvis does not push the
/// user to the switch.
fn folder_deletion_off_reason(switch: Option<&str>) -> String {
    let next = switch.map_or_else(
        || {
            "Tell them so in one sentence, and that they can ask again if they want to delete it. \
             Do not ask them to change a setting"
                .to_owned()
        },
        |switch| {
            format!("The setting that blocks it is « {switch} », off, on the settings page privacy")
        },
    );
    format!(
        "the folder is not empty, and the user has not allowed deleting a folder with its \
         content. Nothing was deleted. {next}. Do not delete what the folder holds one by one"
    )
}

impl PermissionGate {
    /// Separates the planned calls, with each as Jarvis says it in the same order,
    /// from the ones refused with no question.
    fn sort(
        &self,
        assessed: Vec<Assessed>,
        facts: &PlanFacts<'_>,
    ) -> (Vec<PlannedCall>, Vec<String>, Vec<Reviewed>) {
        let mut reviewed = Vec::with_capacity(assessed.len());
        let mut planned = Vec::with_capacity(assessed.len());
        let mut said = Vec::with_capacity(assessed.len());
        // Text from outside may be what asks for the deletion: the switch is
        // not named then (ADR-0130).
        let switch = facts
            .untrusted_sources
            .is_empty()
            .then(|| messages::folder_deletion_switch(self.inner.bus.language()));
        for call in assessed {
            match call {
                Assessed::Planned(call, spoken) => {
                    planned.push(call);
                    said.push(spoken);
                }
                Assessed::Refused { call, reason } => reviewed.push(Reviewed {
                    call,
                    verdict: Verdict::Refuse { reason },
                }),
                Assessed::FolderDeletionOff(call) => reviewed.push(Reviewed {
                    call,
                    verdict: Verdict::Refuse {
                        reason: folder_deletion_off_reason(switch.as_deref()),
                    },
                }),
            }
        }
        (planned, said, reviewed)
    }
}

#[async_trait]
impl PlanGate for PermissionGate {
    async fn review(
        &self,
        turn_id: &TurnId,
        calls: Vec<ToolCall>,
        facts: &PlanFacts<'_>,
        cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        let state = self.inner.state.load_full();
        let assessed = self
            .assess_with(Arc::clone(&state), calls, facts.lang)
            .await;
        let (mut planned, mut said, mut reviewed) = self.sort(assessed, facts);
        // A procedure cannot be created or changed after text from outside
        // (ADR-0183): refused without a card.
        untrusted::refuse_procedures_after_untrusted(
            &mut planned,
            &mut said,
            &mut reviewed,
            facts.untrusted_sources,
        );
        // A step that follows text from outside asks a card (ADR-0030): the
        // model may be carrying out that text.
        untrusted::ask_core_steps_after_untrusted(&mut planned, facts.untrusted_sources);
        // A procedure always asks a card with its task and steps, with no
        // « toujours », whatever the tool's permission (ADR-0183; « Jamais »
        // was already refused in `assess`).
        untrusted::ask_for_procedures(&mut planned, &mut said, facts.lang);
        // A change acting on an identifier read only in an earlier request
        // always asks a card naming the object, with no « toujours », whatever
        // the tool's permission (ADR-0184; « Jamais » was already refused in
        // `assess`).
        untrusted::ask_for_earlier_ids(&mut planned, facts.earlier_ids);
        // A plugin left off turns on only on the user's « oui » (ADR-0099).
        plugins_card::ask_to_turn_on(&mut planned, facts);
        // A connection is added only on the user's click (ADR-0105).
        connections_card::ask_to_add(&mut planned, facts.found, facts.lang);
        // A known account is linked only on the user's « oui » (ADR-0134).
        connections_card::ask_to_link(&mut planned, &mut said, facts.lang, &self.inner.known);
        settings_card::word(&mut planned, facts);
        // Each step's server refuses what a card could not show, names an
        // online object known only by an id, without which the step is
        // refused, and words its card (ADR-0145, JAR-728).
        let cards = self
            .ask_sessions(
                turn_id,
                &mut planned,
                &mut said,
                &mut reviewed,
                facts.lang,
                cancel,
            )
            .await;
        // Every call of a connection, and every tool whose card declares its
        // fields, is shown whole (ADR-0122).
        sending_card::word(&mut planned, &mut said, facts.lang, |call| {
            state.policy(call)
        });
        // The cards a session worded, a connection's or a prepared plugin's
        // (ADR-0145, ADR-0146, ADR-0148, JAR-728).
        session_card::word(&mut planned, &mut said, cards, facts.lang);
        // The object an id stands for is named (ADR-0112).
        named_card::word(&mut planned, &mut said, facts);
        let announced = planned
            .iter()
            .any(|call| !call.read_only || call.needs_validation);
        let to_validate: Vec<ToolCallId> = planned
            .iter()
            .filter(|call| call.needs_validation)
            .map(|call| call.call.id.clone())
            .collect();
        if !announced {
            reviewed.extend(planned.into_iter().map(|call| Reviewed {
                call: call.call,
                verdict: Verdict::Allow,
            }));
            return reviewed;
        }

        let plan = ToolPlan {
            id: PlanId::new(Uuid::now_v7().to_string()),
            announcement: announcement(facts, &planned, &said, &|call| {
                keeps_recipients(&state, call)
            }),
            calls: planned,
            untrusted_sources: {
                let state = self.inner.state.load();
                facts
                    .untrusted_sources
                    .iter()
                    .map(|tool| state.named(tool, facts.lang))
                    .collect()
            },
        };
        if cancel.is_cancelled() {
            reviewed.extend(plan.calls.into_iter().map(|call| Reviewed {
                call: call.call,
                verdict: Verdict::Refuse {
                    reason: "the turn ended before the user answered".to_owned(),
                },
            }));
            return reviewed;
        }
        let bus = &self.inner.bus;
        bus.publish(
            Some(turn_id.clone()),
            Event::ToolPlan { plan: plan.clone() },
        );
        let answer = if to_validate.is_empty() {
            None
        } else {
            let links = account_tool::link_label(&plan, &self.inner.known);
            let Some(answer) = self
                .inner
                .open
                .ask(bus, turn_id, &plan, to_validate, links, cancel)
                .await
            else {
                reviewed.extend(plan.calls.into_iter().map(|call| Reviewed {
                    call: call.call,
                    verdict: Verdict::Refuse {
                        reason: "the turn ended before the user answered".to_owned(),
                    },
                }));
                return reviewed;
            };
            Some(answer)
        };
        reviewed.extend(self.verdicts(plan.calls, answer.as_ref()).await);
        reviewed
    }

    async fn unseen(&self, call: ToolCall, lang: Lang) -> Option<ToolCall> {
        if assess::is_core(&call) {
            return None;
        }
        match self.assess(vec![call], lang).await.pop()? {
            // What `review` would neither announce nor ask.
            Assessed::Planned(planned, _) if planned.read_only && !planned.needs_validation => {
                Some(planned.call)
            }
            Assessed::Planned(..) | Assessed::Refused { .. } | Assessed::FolderDeletionOff(_) => {
                None
            }
        }
    }

    async fn unasked(&self, call: ToolCall) -> Option<ToolCall> {
        if assess::is_core(&call) {
            return None;
        }
        let state = self.inner.state.load_full();
        if !state.rules.allows_whole_tool(&call.tool) {
            return None;
        }
        match self
            .assess_with(state, vec![call], self.inner.bus.language())
            .await
            .pop()?
        {
            Assessed::Planned(planned, _) if !planned.needs_validation => Some(planned.call),
            Assessed::Planned(..) | Assessed::Refused { .. } | Assessed::FolderDeletionOff(_) => {
                None
            }
        }
    }

    fn changes(&self) -> Option<watch::Receiver<u64>> {
        Some(self.inner.changes.subscribe())
    }

    fn untrusted_output(&self, call: &ToolCall) -> bool {
        self.inner.state.load().untrusted_output(call)
    }

    fn changes_nothing(&self, call: &ToolCall) -> bool {
        self.inner.state.load().changes_nothing(call)
    }

    fn ids(&self, call: &ToolCall) -> Vec<String> {
        self.inner.state.load().ids(call)
    }

    fn looks_up(&self, call: &ToolCall) -> bool {
        self.inner.state.load().looks_up(call)
    }

    fn mail(&self, plugin: &PluginId, tool: &str) -> Option<MailUse> {
        self.inner.state.load().mail(plugin, tool)
    }

    fn card(&self, call: &ToolCall) -> Vec<CardField> {
        self.inner
            .state
            .load()
            .policy(call)
            .map_or_default(|policy| policy.card.clone())
    }

    fn hears(&self, plugin: &PluginId, tool: &str) -> bool {
        self.inner.state.load().hears(plugin, tool)
    }

    fn changes_heard(&self, tool: &str) -> bool {
        self.inner.state.load().changes_heard(tool)
    }

    fn reads_file(&self, call: &ToolCall) -> Option<String> {
        self.inner.state.load().reads_file(call)
    }

    fn slow(&self, call: &ToolCall, lang: Lang) -> Option<String> {
        self.inner.state.load().slow(call, lang)
    }

    fn receipt(
        &self,
        call: &ToolCall,
        outcome: ToolOutcome,
        name: Option<&str>,
        lang: Lang,
    ) -> Option<String> {
        self.inner
            .state
            .load()
            .receipt(call, outcome, name, lang, &self.inner.known)
    }

    fn never(&self, tool: &str) -> bool {
        self.inner.state.load().rules.refuses_tool(tool)
    }

    fn register(&self, plugin_id: &PluginId, tools: Vec<ToolPolicy>) {
        let Ok(()) = self.change(|state| {
            // Replaces the plugin's tools: one taken off its manifest keeps
            // no policy (ADR-0053).
            state.policies.retain(|(plugin, _), _| plugin != plugin_id);
            for mut tool in tools {
                // A tool its manifest's check would refuse is left out, so it
                // never runs (ADR-0053): the gate never judges a combination
                // it cannot read (ADR-0116). A manifest is checked before it
                // gets here (`validate`), so this only guards a tool built
                // elsewhere.
                if let Err(err) = ToolRules::check(&tool) {
                    tracing::error!(plugin = %plugin_id, error = %err, "a tool left out: its policy disagrees");
                    continue;
                }
                // The name moves into the key, the rest into the rules.
                let name = std::mem::take(&mut tool.name);
                if let Ok(rules) = ToolRules::try_from(tool) {
                    state.policies.insert((plugin_id.clone(), name), rules);
                }
            }
            Ok::<_, Infallible>(())
        });
        self.notify_changed();
    }

    fn unregister(&self, plugin_id: &PluginId) {
        let Ok(()) = self.change(|state| {
            let left = state
                .policies
                .extract_if(|(plugin, _), _| plugin == plugin_id);
            state.left.extend(left);
            Ok::<_, Infallible>(())
        });
        self.notify_changed();
    }
}

impl PermissionGate {
    /// Asks each step's server, through the [`ObjectReader`](super::ObjectReader)
    /// port, what it refuses, the name of the online object a validated step
    /// acts on and what its card says (ADR-0145), bounded by [`TOOL_TIMEOUT`]
    /// and `cancel` with no lock held. A step refused, or whose object cannot
    /// be named (or whose lookup tool is set to « Jamais »), is moved out of
    /// `planned`/`said` and into `reviewed`. Returns the card of each step
    /// kept, in the order of `planned`.
    async fn ask_sessions(
        &self,
        turn_id: &TurnId,
        planned: &mut Vec<PlannedCall>,
        said: &mut Vec<String>,
        reviewed: &mut Vec<Reviewed>,
        lang: Lang,
        cancel: &CancellationToken,
    ) -> Vec<Option<CallCard>> {
        let Some(reader) = self.inner.objects.get() else {
            return Vec::new();
        };
        let mut kept_planned = Vec::with_capacity(planned.len());
        let mut kept_said = Vec::with_capacity(said.len());
        let mut cards = Vec::with_capacity(planned.len());
        let mut cancelled = false;
        for (item, spoken) in planned.drain(..).zip(said.drain(..)) {
            if cancelled {
                refuse_call(
                    reviewed,
                    item.call,
                    "the turn ended before the user answered".to_owned(),
                );
                continue;
            }
            let Some(session) = reader.session(&item.call) else {
                kept_planned.push(item);
                kept_said.push(spoken);
                cards.push(None);
                continue;
            };
            match self
                .ask_session(session.as_ref(), turn_id, item, spoken, lang, cancel)
                .await
            {
                SessionStep::Kept { item, spoken, card } => {
                    kept_planned.push(*item);
                    kept_said.push(spoken);
                    cards.push(card);
                }
                SessionStep::Refused { call, reason } => {
                    refuse_call(reviewed, call, reason);
                    if cancel.is_cancelled() {
                        cancelled = true;
                        for kept in kept_planned.drain(..) {
                            refuse_call(
                                reviewed,
                                kept.call,
                                "the turn ended before the user answered".to_owned(),
                            );
                        }
                        kept_said.clear();
                        cards.clear();
                    }
                }
            }
        }
        *planned = kept_planned;
        *said = kept_said;
        cards
    }

    /// One step's server: its refusal, its card and the name of the object it
    /// acts on, the same rules as [`Self::ask_sessions`].
    #[expect(
        clippy::too_many_lines,
        reason = "one step's refusal, card, lookup and second prepare in order"
    )]
    async fn ask_session(
        &self,
        session: &dyn McpSession,
        turn_id: &TurnId,
        item: PlannedCall,
        spoken: String,
        lang: Lang,
        cancel: &CancellationToken,
    ) -> SessionStep {
        let prepared = prepare_step(session, &item.call, None, lang, cancel).await;
        let (refused_before_card, mut card, lookup) = if let Some(prepared) = &prepared {
            let before = match prepared.refusal.clone() {
                Some(CallRefusal::Always(reason)) => {
                    return SessionStep::Refused {
                        call: item.call,
                        reason,
                    };
                }
                Some(CallRefusal::BeforeCard(reason)) => Some(reason),
                None => None,
            };
            (before, prepared.card.clone(), prepared.lookup.clone())
        } else {
            let before = match session.refusal(&item.call) {
                Some(CallRefusal::Always(reason)) => {
                    return SessionStep::Refused {
                        call: item.call,
                        reason,
                    };
                }
                Some(CallRefusal::BeforeCard(reason)) => Some(reason),
                None => None,
            };
            (before, None, None)
        };
        let lookup = lookup
            .or_else(|| session.object_tool(&item.call))
            .filter(|_| item.needs_validation);
        let Some(lookup) = lookup else {
            if let Some(reason) = refused_before_card.filter(|_| item.needs_validation) {
                return SessionStep::Refused {
                    call: item.call,
                    reason,
                };
            }
            if prepared.is_none() {
                card = card_of(session, &item.call, None, lang);
            }
            return SessionStep::Kept {
                item: Box::new(item),
                spoken,
                card,
            };
        };
        if self.inner.state.load().rules.refuses_tool(&lookup.name) {
            return SessionStep::Refused {
                call: item.call,
                reason: format!(
                    "the {} could not be named because reading its metadata is set to Never \
                     (Jamais)",
                    noun(lookup.kind)
                ),
            };
        }
        if let Some(reason) = refused_before_card {
            return SessionStep::Refused {
                call: item.call,
                reason,
            };
        }
        let kind = lookup.kind;
        match lookup_object(session, turn_id, &item.call, lookup, cancel).await {
            Ok(CallObject::Named(name)) => {
                let late = if prepared.is_some() {
                    match prepare_step(session, &item.call, Some(&name), lang, cancel).await {
                        Some(second) => (second.refusal, second.card),
                        None => (Some(CallRefusal::Always(UNPREPARED.to_owned())), None),
                    }
                } else {
                    let worded = card_of(session, &item.call, Some(&name), lang);
                    (None, worded)
                };
                if let Some(CallRefusal::Always(reason) | CallRefusal::BeforeCard(reason)) = late.0
                {
                    return SessionStep::Refused {
                        call: item.call,
                        reason,
                    };
                }
                match late.1 {
                    Some(late_card) => SessionStep::Kept {
                        item: Box::new(item),
                        spoken,
                        card: Some(late_card),
                    },
                    None if prepared.is_some() => SessionStep::Refused {
                        call: item.call,
                        reason: UNPREPARED.to_owned(),
                    },
                    None => SessionStep::Kept {
                        item: Box::new(item),
                        spoken,
                        card,
                    },
                }
            }
            // The session already asked for a name: `Unneeded` fails closed.
            Ok(CallObject::Unknown | CallObject::Unneeded) => SessionStep::Refused {
                call: item.call,
                reason: unnamed(kind),
            },
            Err(reason) => SessionStep::Refused {
                call: item.call,
                reason,
            },
        }
    }
}

/// What one step of [`PermissionGate::ask_session`] came to.
enum SessionStep {
    /// The call stays, with the card its server worded.
    Kept {
        item: Box<PlannedCall>,
        spoken: String,
        card: Option<CallCard>,
    },
    /// The call is refused with this reason.
    Refused { call: ToolCall, reason: String },
}

/// Why a call is refused when the plugin's prepared answer is missing.
const UNPREPARED: &str = "the action's card could not be prepared, so it was refused";

/// What `session` prepares for `call`, bounded by [`TOOL_TIMEOUT`] and
/// `cancel` with no lock held; a plugin's missing or late answer fails
/// closed.
async fn prepare_step(
    session: &dyn McpSession,
    call: &ToolCall,
    object: Option<&str>,
    lang: Lang,
    cancel: &CancellationToken,
) -> Option<Prepared> {
    let prep_cancel = cancel.child_token();
    let _cancel_on_drop = prep_cancel.clone().drop_guard();
    let failed = || Prepared {
        refusal: Some(CallRefusal::Always(UNPREPARED.to_owned())),
        card: None,
        lookup: None,
    };
    tokio::select! {
        biased;
        () = cancel.cancelled() => Some(failed()),
        outcome = tokio::time::timeout(
            TOOL_TIMEOUT,
            session.prepare(call, object, lang, prep_cancel),
        ) => match outcome {
            Ok(prepared) => prepared,
            Err(_elapsed) => Some(failed()),
        },
    }
}

/// The card `session` words for `call`, a connection's alone: the gate trusts
/// that text, and a plugin is another process. A prepared card comes through
/// [`McpSession::prepare`] instead.
fn card_of(
    session: &dyn McpSession,
    call: &ToolCall,
    object: Option<&str>,
    lang: Lang,
) -> Option<CallCard> {
    if !call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX) {
        return None;
    }
    session.card(call, object, lang)
}

/// Reads one step's online object name through `session`, bounded by
/// [`TOOL_TIMEOUT`] and `cancel` with no lock held (ADR-0145).
async fn lookup_object(
    session: &dyn McpSession,
    turn_id: &TurnId,
    call: &ToolCall,
    lookup: ObjectTool,
    cancel: &CancellationToken,
) -> Result<CallObject, String> {
    let lookup_cancel = cancel.child_token();
    let _cancel_on_drop = lookup_cancel.clone().drop_guard();
    tokio::select! {
        biased;
        () = cancel.cancelled() => {
            Err(format!("the turn ended before the {} could be named", noun(lookup.kind)))
        }
        () = tokio::time::sleep(TOOL_TIMEOUT) => {
            Err(format!(
                "reading the {} name timed out before asking the user, so the action was \
                 refused",
                noun(lookup.kind)
            ))
        }
        found = session.object(turn_id, call, lookup_cancel) => Ok(found),
    }
}

/// An object's kind, as the model reads it.
fn noun(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Spreadsheet => "spreadsheet",
        ObjectKind::Document => "document",
        ObjectKind::Presentation => "presentation",
        ObjectKind::File => "file",
    }
}

/// What the model reads when the object of a step could not be named.
fn unnamed(kind: ObjectKind) -> String {
    match kind {
        ObjectKind::File => {
            "the file could not be named before asking the user, so the action was refused"
                .to_owned()
        }
        ObjectKind::Spreadsheet | ObjectKind::Document | ObjectKind::Presentation => format!(
            "the {} could not be named before asking the user, so nothing was done. Ask the \
             user for its link, or to link the account that finds it by name",
            noun(kind)
        ),
    }
}

fn refuse_call(reviewed: &mut Vec<Reviewed>, mut call: ToolCall, reason: String) {
    call.decision = Some(Decision::Deny);
    reviewed.push(Reviewed {
        call,
        verdict: Verdict::Refuse { reason },
    });
}

#[cfg(test)]
mod tests {
    use super::{Lang, messages};

    #[test]
    fn the_switch_is_named_as_the_hud_has_it() {
        for (lang, texts) in [
            (
                Lang::Fr,
                include_str!("../../../jarvis-shell/src/lib/texts/settings/texts/fr.ftl"),
            ),
            (
                Lang::En,
                include_str!("../../../jarvis-shell/src/lib/texts/settings/texts/en.ftl"),
            ),
        ] {
            let switch = messages::folder_deletion_switch(lang);
            let shown = format!("settings-permissions-folderDeletion = {switch}");
            assert!(texts.lines().any(|line| line == shown), "{shown}");
        }
    }
}
