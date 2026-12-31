//! A step that follows text from outside (ADR-0030): the model may have been
//! steered by that text. `memory.remember` (for a preference),
//! `plugins.enable`, `connections.add` and `connections.link` then ask a card,
//! never run direct, and the answer counts once: the plan already names the
//! sources, and a lasting rule would keep what that text may have chosen.
//!
//! A procedure (`memory.remember` with `task`) goes further: after text from
//! outside it is refused without a card, so a page or mail can neither create
//! nor change a procedure; otherwise it asks a card every time with its task
//! and steps, with no « toujours », whatever the tool's permission (exception
//! to ADR-0084; « Jamais » was already refused in `assess`).

use jarvis_protocol::{
    AlwaysOffer, Decision, Lang, PermissionReason, PlannedCall, ToolAsk, ToolCall, ToolCallId,
};

use crate::account_tool;
use crate::agent::{Reviewed, Verdict};
use crate::connections_tool;
use crate::memory_tool::{self, Remembered};
use crate::messages;
use crate::plugins_tool;

/// Whether `call` is a core step whose answer counts once: it asks a card
/// after text from outside, and « always » is never offered for it.
pub(super) fn asked_once(call: &ToolCall) -> bool {
    memory_tool::is_remember(call)
        || plugins_tool::is_enable(call)
        || connections_tool::is_add(call)
        || account_tool::is_link(call)
}

/// Refuses every procedure `memory.remember` of `calls` without a card when
/// the turn read text from outside (`untrusted_sources`).
pub(super) fn refuse_procedures_after_untrusted(
    calls: &mut Vec<PlannedCall>,
    said: &mut Vec<String>,
    reviewed: &mut Vec<Reviewed>,
    untrusted_sources: &[String],
) {
    if untrusted_sources.is_empty() {
        return;
    }
    let mut kept_calls = Vec::with_capacity(calls.len());
    let mut kept_said = Vec::with_capacity(said.len());
    for (mut planned, spoken) in calls.drain(..).zip(said.drain(..)) {
        if memory_tool::is_procedure(&planned.call) {
            planned.call.decision = Some(Decision::Deny);
            reviewed.push(Reviewed {
                call: planned.call,
                verdict: Verdict::Refuse {
                    reason: "a procedure cannot be created or changed after reading text from \
                             outside"
                        .to_owned(),
                },
            });
        } else {
            kept_calls.push(planned);
            kept_said.push(spoken);
        }
    }
    *calls = kept_calls;
    *said = kept_said;
}

/// Makes each step of `calls` that is [`asked_once`] wait for a card, when
/// the turn read text from outside (`untrusted_sources`).
pub(super) fn ask_core_steps_after_untrusted(
    calls: &mut [PlannedCall],
    untrusted_sources: &[String],
) {
    if untrusted_sources.is_empty() {
        return;
    }
    for call in calls {
        if asked_once(&call.call) {
            call.needs_validation = true;
            call.always = AlwaysOffer::Never;
            call.call.decision = Some(Decision::Ask);
        }
    }
}

/// Makes each procedure `memory.remember` of `calls` wait for a card showing
/// its task and steps, with no « toujours », whatever the tool's permission.
pub(super) fn ask_for_procedures(calls: &mut [PlannedCall], said: &mut [String], lang: Lang) {
    for (planned, spoken) in calls.iter_mut().zip(said) {
        if !memory_tool::is_procedure(&planned.call) {
            continue;
        }
        // Invalid arguments were already refused in `assess`.
        let Ok(Remembered::Procedure { task, steps }) =
            memory_tool::remembered(&planned.call.arguments)
        else {
            continue;
        };
        let text = messages::remember_procedure_step(lang, &task);
        text.clone_into(spoken);
        planned.needs_validation = true;
        planned.reason = Some(PermissionReason::SensitiveSetting);
        planned.always = AlwaysOffer::Never;
        planned.value = Some(steps);
        planned.call.decision = Some(Decision::Ask);
        planned.call.summary = Some(text.clone());
        planned.summary = text;
    }
}

/// Makes each change of `calls` acting on an identifier read only in an
/// earlier request (`earlier_ids`) wait for a card, with no « toujours »,
/// whatever the tool's permission (ADR-0184; « Jamais » was already refused in
/// `assess`).
pub(super) fn ask_for_earlier_ids(calls: &mut [PlannedCall], earlier_ids: &[ToolCallId]) {
    if earlier_ids.is_empty() {
        return;
    }
    for planned in calls {
        if planned.read_only || !earlier_ids.contains(&planned.call.id) {
            continue;
        }
        planned.needs_validation = true;
        planned.always = AlwaysOffer::Never;
        planned.call.decision = Some(Decision::Ask);
        // Keep a one-shot or off-computer effect or guard (`ProtectedFolder`,
        // `each-time`, `leaves`…) so its stricter semantics stay intact.
        let keep = planned.this_time_only()
            || (planned.effect.ask != ToolAsk::Never && planned.effect.leaves);
        if !keep {
            planned.reason = Some(PermissionReason::EarlierId);
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolCallId};
    use serde_json::json;

    use super::{
        AlwaysOffer, Decision, Lang, PermissionReason, PlannedCall, ToolAsk, ToolCall, ToolEffect,
        Verdict, ask_core_steps_after_untrusted, ask_for_earlier_ids, ask_for_procedures,
        refuse_procedures_after_untrusted,
    };
    use crate::permissions::assess::core_policy;

    fn planned(tool: &str, plugin: &str) -> PlannedCall {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({ "text": "sois bref" }),
            decision: Some(Decision::Allow),
            summary: None,
            label: None,
        };
        PlannedCall {
            call,
            summary: tool.to_owned(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Never,
            },
            needs_validation: false,
            value: Some("sois bref".to_owned()),
            folder: None,
            always: AlwaysOffer::Tool,
            connection: None,
        }
    }

    fn planned_procedure() -> PlannedCall {
        let mut call = planned("memory.remember", CORE_PLUGIN);
        call.call.arguments = json!({
            "task": "fiche de révision",
            "text": "Fais d'abord un plan, puis ajoute des exemples.",
        });
        call
    }

    #[test]
    fn a_preference_after_clean_text_runs_as_it_is() {
        let mut calls = [planned("memory.remember", CORE_PLUGIN)];
        ask_core_steps_after_untrusted(&mut calls, &[]);
        assert!(!calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Allow));
        assert!(
            core_policy("memory.remember").is_some(),
            "the policy exists"
        );
    }

    #[test]
    fn a_preference_after_text_from_outside_is_asked_once() {
        let mut calls = [planned("memory.remember", CORE_PLUGIN)];
        ask_core_steps_after_untrusted(&mut calls, &["web.fetch".to_owned()]);
        assert!(calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Ask));
        assert_eq!(calls[0].always, AlwaysOffer::Never);
        assert_eq!(calls[0].value.as_deref(), Some("sois bref"));
    }

    #[test]
    fn a_procedure_after_text_from_outside_is_refused_without_a_card() {
        let mut calls = vec![planned_procedure(), planned("memory.remember", CORE_PLUGIN)];
        let mut said = vec!["a".to_owned(), "b".to_owned()];
        let mut reviewed = Vec::new();
        refuse_procedures_after_untrusted(
            &mut calls,
            &mut said,
            &mut reviewed,
            &["web.fetch".to_owned()],
        );
        assert_eq!(calls.len(), 1, "only the preference remains in the plan");
        assert_eq!(said, ["b"]);
        assert_eq!(reviewed.len(), 1);
        assert_eq!(reviewed[0].call.decision, Some(Decision::Deny));
        assert!(matches!(reviewed[0].verdict, Verdict::Refuse { .. }));
    }

    #[test]
    fn a_procedure_always_asks_a_card_with_task_and_steps_without_always() {
        let mut calls = [planned_procedure()];
        let mut said = ["Retenir".to_owned()];
        ask_for_procedures(&mut calls, &mut said, Lang::Fr);
        let [call] = calls;
        assert!(call.needs_validation);
        assert_eq!(call.call.decision, Some(Decision::Ask));
        assert_eq!(call.reason, Some(PermissionReason::SensitiveSetting));
        assert_eq!(call.always, AlwaysOffer::Never);
        assert_eq!(
            call.summary,
            "Retenir la procédure pour « fiche de révision »"
        );
        assert_eq!(said, ["Retenir la procédure pour « fiche de révision »"]);
        assert_eq!(
            call.value.as_deref(),
            Some("Fais d'abord un plan, puis ajoute des exemples.")
        );
    }

    #[test]
    fn a_plugin_turned_on_after_text_from_outside_is_asked() {
        let mut calls = [planned("plugins.enable", CORE_PLUGIN)];
        ask_core_steps_after_untrusted(&mut calls, &["web.fetch".to_owned()]);
        assert!(calls[0].needs_validation);
        assert_eq!(calls[0].always, AlwaysOffer::Never);
    }

    #[test]
    fn another_step_and_another_plugins_remember_are_left_alone() {
        let mut calls = [
            planned("settings.set", CORE_PLUGIN),
            planned("memory.remember", "jarvis.other"),
        ];
        ask_core_steps_after_untrusted(&mut calls, &["web.fetch".to_owned()]);
        for call in &calls {
            assert!(!call.needs_validation, "{call:?}");
            assert_eq!(call.call.decision, Some(Decision::Allow));
        }
    }

    #[test]
    fn a_change_with_an_earlier_id_always_asks_a_card_without_always() {
        let mut update = planned("reminders.update", "jarvis.reminders");
        update.call.id = ToolCallId::new("c1");
        let mut cancel = planned("reminders.cancel", "jarvis.reminders");
        cancel.call.id = ToolCallId::new("c2");
        cancel.effect = ToolEffect {
            changes: true,
            reversible: false,
            leaves: false,
            ask: ToolAsk::Default,
        };
        let mut read = planned("notes.read", "jarvis.notes");
        read.call.id = ToolCallId::new("c3");
        read.read_only = true;
        let mut fresh = planned("reminders.update", "jarvis.reminders");
        fresh.call.id = ToolCallId::new("c4");

        let mut calls = [update, cancel, read, fresh];
        ask_for_earlier_ids(
            &mut calls,
            &[
                ToolCallId::new("c1"),
                ToolCallId::new("c2"),
                ToolCallId::new("c3"),
            ],
        );
        let [update, cancel, read, fresh] = calls;
        for asked in [&update, &cancel] {
            assert!(asked.needs_validation);
            assert_eq!(asked.call.decision, Some(Decision::Ask));
            assert_eq!(asked.reason, Some(PermissionReason::EarlierId));
            assert_eq!(asked.always, AlwaysOffer::Never);
        }
        assert!(!read.needs_validation);
        assert!(!fresh.needs_validation);
    }
}
