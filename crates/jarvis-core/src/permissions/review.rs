//! The gate as the agent loop sees it ([`PlanGate`]): a plan reviewed,
//! announced and asked, a read let run unseen, and the plugins' tools
//! learnt and forgotten.

use std::collections::HashMap;
use std::convert::Infallible;

use async_trait::async_trait;
use jarvis_protocol::{
    CallObject, Decision, Event, Lang, PlanId, PlannedCall, PluginId, ToolCall, ToolCallId,
    ToolOutcome, ToolPlan, ToolPolicy, ToolRules, TurnId,
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::assess::{self, Assessed};
use super::ports::ObjectReader;
use super::spoken::announcement;
use super::{
    PermissionGate, connections_card, docs_card, drive_card, named_card, plugins_card,
    sending_card, settings_card, sheets_card, slides_card, untrusted,
};
use crate::agent::{PlanFacts, PlanGate, Reviewed, TOOL_TIMEOUT, Verdict};

#[async_trait]
impl PlanGate for PermissionGate {
    async fn review(
        &self,
        turn_id: &TurnId,
        calls: Vec<ToolCall>,
        facts: &PlanFacts<'_>,
        cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        let mut reviewed = Vec::with_capacity(calls.len());
        let mut planned = Vec::with_capacity(calls.len());
        // Each planned step as Jarvis says it, in the same order.
        let mut said = Vec::with_capacity(calls.len());
        for assessed in self.assess(calls, facts.lang).await {
            match assessed {
                Assessed::Planned(call, spoken) => {
                    planned.push(call);
                    said.push(spoken);
                }
                Assessed::Refused { call, reason } => reviewed.push(Reviewed {
                    call,
                    verdict: Verdict::Refuse { reason },
                }),
            }
        }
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
        // A plugin left off turns on only on the user's « oui » (ADR-0099).
        plugins_card::ask_to_turn_on(&mut planned, facts);
        // A connection is added only on the user's click (ADR-0105).
        connections_card::ask_to_add(&mut planned, facts.found, facts.lang);
        // A known account is linked only on the user's « oui » (ADR-0134).
        connections_card::ask_to_link(&mut planned, &mut said, facts.lang);
        settings_card::word(&mut planned, facts);
        // Online objects named only by an id are read from their server before
        // the card shows; without a name, the step is refused (ADR-0145).
        let objects = self
            .resolve_objects(turn_id, &mut planned, &mut said, &mut reviewed, cancel)
            .await;
        // Every call of a connection, and every mail a plugin sends, is shown
        // whole (ADR-0122).
        sending_card::word(&mut planned, &mut said, facts.lang);
        // Google Drive change cards name the file and hide its raw id (ADR-0145).
        drive_card::word(&mut planned, &mut said, &objects, facts.lang);
        // Google Sheets change cards name the spreadsheet and show every cell
        // (ADR-0146).
        sheets_card::word(&mut planned, &mut said, &objects, facts.lang);
        // Google Docs change cards name the document and show every change
        // (ADR-0148).
        docs_card::word(&mut planned, &mut said, &objects, facts.lang);
        // Google Slides change cards name the presentation and show every
        // change (ADR-0148).
        slides_card::word(&mut planned, &mut said, &objects, facts.lang);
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
            announcement: announcement(facts, &planned, &said),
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
            let Some(answer) = self
                .inner
                .open
                .ask(bus, turn_id, &plan, to_validate, cancel)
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
            Assessed::Planned(..) | Assessed::Refused { .. } => None,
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
            Assessed::Planned(..) | Assessed::Refused { .. } => None,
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

    fn live_data(&self, plugin: &PluginId, tool: &str) -> bool {
        self.inner.state.load().live_data(plugin, tool)
    }

    fn opens(&self, plugin: &PluginId, tool: &str, extension: &str) -> Option<String> {
        self.inner.state.load().opens(plugin, tool, extension)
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
        self.inner.state.load().receipt(call, outcome, name, lang)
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
    /// Reads the name of the online object each validated step acts on through
    /// the [`ObjectReader`](super::ObjectReader) port, bounded by
    /// [`TOOL_TIMEOUT`] and `cancel` with no lock held (ADR-0145). A step
    /// whose object cannot be named (or whose lookup tool is set to « Jamais »)
    /// is moved out of `planned`/`said` and into `reviewed` as refused.
    async fn resolve_objects(
        &self,
        turn_id: &TurnId,
        planned: &mut Vec<PlannedCall>,
        said: &mut Vec<String>,
        reviewed: &mut Vec<Reviewed>,
        cancel: &CancellationToken,
    ) -> HashMap<ToolCallId, String> {
        let mut objects = HashMap::new();
        let Some(reader) = self.inner.objects.get() else {
            return objects;
        };
        let mut kept_planned = Vec::with_capacity(planned.len());
        let mut kept_said = Vec::with_capacity(said.len());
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
            let lookup_tool = reader.lookup_tool(&item.call);
            if let Some(reason) = refused_even_without_card(lookup_tool, &item.call) {
                refuse_call(reviewed, item.call, reason);
                continue;
            }
            if !item.needs_validation {
                kept_planned.push(item);
                kept_said.push(spoken);
                continue;
            }
            let Some(lookup_tool) = lookup_tool else {
                kept_planned.push(item);
                kept_said.push(spoken);
                continue;
            };
            if self.inner.state.load().rules.refuses_tool(lookup_tool) {
                refuse_call(
                    reviewed,
                    item.call,
                    format!(
                        "the {} could not be named because reading its metadata is set to Never \
                         (Jamais)",
                        noun(lookup_tool)
                    ),
                );
                continue;
            }
            if let Some(reason) = invalid_object_call(lookup_tool, &item.call) {
                refuse_call(reviewed, item.call, reason);
                continue;
            }
            let outcome =
                lookup_object(reader.as_ref(), turn_id, &item.call, lookup_tool, cancel).await;
            match outcome {
                Ok(CallObject::Named(name)) => {
                    objects.insert(item.call.id.clone(), name);
                    kept_planned.push(item);
                    kept_said.push(spoken);
                }
                // `lookup_tool` already required a name from the server:
                // `Unneeded` (e.g. connection detached mid-review) fails closed.
                Ok(CallObject::Unknown | CallObject::Unneeded) => {
                    refuse_call(reviewed, item.call, unnamed(lookup_tool));
                }
                Err(reason) => {
                    refuse_call(reviewed, item.call, reason);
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
                    }
                }
            }
        }
        *planned = kept_planned;
        *said = kept_said;
        objects
    }
}

/// Why a call is refused whether or not a card asks: « Toujours » must not let
/// a formula or an emptied cell through a simple write (ADR-0146), nor hidden
/// characters into a document or a presentation (ADR-0148).
fn refused_even_without_card(lookup_tool: Option<&str>, call: &ToolCall) -> Option<String> {
    match lookup_tool {
        Some(sheets_card::LOOKUP_TOOL) => sheets_card::invalid_call(call),
        Some(docs_card::LOOKUP_TOOL) => docs_card::invalid_call(call),
        Some(slides_card::LOOKUP_TOOL) => slides_card::invalid_call(call),
        _ => None,
    }
}

/// Why an object-lookup call cannot be shown on a card before calling Google.
fn invalid_object_call(lookup_tool: &str, call: &ToolCall) -> Option<String> {
    if lookup_tool == "get_file_metadata" {
        drive_card::invalid_call(call)
    } else {
        None
    }
}

/// Reads one step's online object name through `reader`, bounded by
/// [`TOOL_TIMEOUT`] and `cancel` with no lock held (ADR-0145).
async fn lookup_object(
    reader: &dyn ObjectReader,
    turn_id: &TurnId,
    call: &ToolCall,
    lookup_tool: &str,
    cancel: &CancellationToken,
) -> Result<CallObject, String> {
    let lookup_cancel = cancel.child_token();
    let _cancel_on_drop = lookup_cancel.clone().drop_guard();
    tokio::select! {
        biased;
        () = cancel.cancelled() => {
            Err(format!("the turn ended before the {} could be named", noun(lookup_tool)))
        }
        () = tokio::time::sleep(TOOL_TIMEOUT) => {
            Err(format!(
                "reading the {} name timed out before asking the user, so the action was \
                 refused",
                noun(lookup_tool)
            ))
        }
        found = reader.object(turn_id, call, lookup_cancel) => Ok(found),
    }
}

/// What a lookup tool names, as the model reads it.
fn noun(lookup_tool: &str) -> &'static str {
    match lookup_tool {
        sheets_card::LOOKUP_TOOL => "spreadsheet",
        docs_card::LOOKUP_TOOL => "document",
        slides_card::LOOKUP_TOOL => "presentation",
        _ => "file",
    }
}

/// What the model reads when the object of a step could not be named.
fn unnamed(lookup_tool: &str) -> String {
    match noun(lookup_tool) {
        "file" => "the file could not be named before asking the user, so the action was refused"
            .to_owned(),
        noun => format!(
            "the {noun} could not be named before asking the user, so nothing was done. Ask the \
             user for its link, or to link Google Drive so that it can be found by its name"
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
