//! The gate as the agent loop sees it ([`PlanGate`]): a plan reviewed,
//! announced and asked, a read let run unseen, and the plugins' tools
//! learnt and forgotten.

use std::convert::Infallible;

use async_trait::async_trait;
use jarvis_protocol::{
    Event, HudView, Lang, PlanId, PluginId, ToolCall, ToolCallId, ToolPlan, ToolPolicy, ToolRules,
    TurnId,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::assess::{self, Assessed};
use super::spoken::announcement;
use super::{
    PermissionGate, connections_card, named_card, plugins_card, sending_card, settings_card,
    untrusted,
};
use crate::agent::{PlanFacts, PlanGate, Reviewed, Verdict};

/// The place of the HUD's settings where the user lets Jarvis delete a
/// folder that is not empty: « Accès aux dossiers », in « Confidentialité »
/// (`FOLDERS_PAGE` of `nav/screen.ts`).
const FOLDERS_PAGE: &str = "folders";

/// What the model reads when such a deletion is off and the settings open on
/// the switch, named as the HUD writes it (`folderDeletion` of its texts).
const FOLDER_DELETION_OFF: &str = "the folder is not empty, and the user has not allowed deleting \
     a folder with its content. Nothing was deleted. Their settings are now open on the switch \
     that allows it, « Supprimer les dossiers remplis »: tell them in one sentence to turn it on, \
     then to ask again. Do not delete what the folder holds one by one";

/// The same after text from outside, which may be what asks for the
/// deletion: the settings do not open, and Jarvis does not push the user to
/// the switch.
const FOLDER_DELETION_OFF_AFTER_UNTRUSTED: &str = "the folder is not empty, and the user has not \
     allowed deleting a folder with its content. Nothing was deleted. Tell them so in one \
     sentence, and that they can ask again if they want to delete it. Do not ask them to change \
     a setting. Do not delete what the folder holds one by one";

/// Why the deletion of a filled folder is refused while it is off, `outside`:
/// after text from outside.
const fn folder_deletion_off_reason(outside: bool) -> &'static str {
    if outside {
        FOLDER_DELETION_OFF_AFTER_UNTRUSTED
    } else {
        FOLDER_DELETION_OFF
    }
}

impl PermissionGate {
    /// Opens the settings on the switch that allows deleting a filled folder:
    /// the user reads it as Jarvis tells them of it, once for the step.
    fn show_folder_deletion(&self, turn_id: &TurnId) {
        self.inner.bus.publish(
            Some(turn_id.clone()),
            Event::UiShow {
                view: HudView::Settings {
                    page: Some(FOLDERS_PAGE.to_owned()),
                },
            },
        );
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
        let mut reviewed = Vec::with_capacity(calls.len());
        let mut planned = Vec::with_capacity(calls.len());
        // Each planned step as Jarvis says it, in the same order.
        let mut said = Vec::with_capacity(calls.len());
        let mut folder_deletion_off = false;
        let outside = !facts.untrusted_sources.is_empty();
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
                Assessed::FolderDeletionOff(call) => {
                    folder_deletion_off = true;
                    reviewed.push(Reviewed {
                        call,
                        verdict: Verdict::Refuse {
                            reason: folder_deletion_off_reason(outside).to_owned(),
                        },
                    });
                }
            }
        }
        // Text from outside may be what asks for the deletion: it does not
        // bring the user to the switch (ADR-0130).
        if folder_deletion_off && !outside {
            self.show_folder_deletion(turn_id);
        }
        // A step that follows text from outside asks a card (ADR-0030): the
        // model may be carrying out that text.
        untrusted::ask_core_steps_after_untrusted(&mut planned, facts.untrusted_sources);
        // A plugin left off turns on only on the user's « oui » (ADR-0099).
        plugins_card::ask_to_turn_on(&mut planned, facts);
        // A connection is added only on the user's click (ADR-0105).
        connections_card::ask_to_add(&mut planned, facts.lang);
        settings_card::word(&mut planned, facts);
        // What a connection sends or deletes is shown whole (ADR-0122).
        sending_card::word(&mut planned, &mut said, facts.lang);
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
            Assessed::Planned(..) | Assessed::Refused { .. } | Assessed::FolderDeletionOff(_) => {
                None
            }
        }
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

    fn live_data(&self, plugin: &PluginId, tool: &str) -> bool {
        self.inner.state.load().live_data(plugin, tool)
    }

    fn slow(&self, call: &ToolCall, lang: Lang) -> Option<String> {
        self.inner.state.load().slow(call, lang)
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
    }

    fn unregister(&self, plugin_id: &PluginId) {
        let Ok(()) = self.change(|state| {
            state.policies.retain(|(plugin, _), _| plugin != plugin_id);
            Ok::<_, Infallible>(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_where_and_as_the_hud_has_it() {
        let screen = include_str!("../../../jarvis-shell/src/lib/nav/screen.ts");
        assert!(
            screen.contains(&format!("FOLDERS_PAGE = \"{FOLDERS_PAGE}\"")),
            "the page the HUD opens on the folders"
        );
        let texts = include_str!("../../../jarvis-shell/src/lib/texts/settings.ts");
        let label = texts
            .split_once("folderDeletion: \"")
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(label, _)| label)
            .expect("the HUD names the switch");
        assert!(
            FOLDER_DELETION_OFF.contains(&format!("« {label} »")),
            "{label}"
        );
    }
}
