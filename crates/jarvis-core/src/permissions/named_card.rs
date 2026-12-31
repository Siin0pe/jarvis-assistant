//! A step on an object named by its id alone (`ids`, ADR-0112): its card and
//! its sentence say the object's name, as the plugin's own listing gave it.
//! « Annuler un rappel ? » had the user say « oui » without knowing which one
//! goes (JAR-496).

use jarvis_protocol::{Lang, PlannedCall};

use crate::agent::PlanFacts;
use crate::messages;

/// Adds to each of `calls`, and to its sentence in `said` (same order), the
/// name of the object it acts on, when `facts` holds it.
pub(super) fn word(calls: &mut [PlannedCall], said: &mut [String], facts: &PlanFacts<'_>) {
    for (planned, said) in calls.iter_mut().zip(said) {
        let Some(name) = facts.named.get(&planned.call.id) else {
            continue;
        };
        let name = quoted(name, facts.lang);
        planned.summary.push_str(&name);
        planned.call.summary = Some(planned.summary.clone());
        said.push_str(&name);
    }
}

/// `name` as it follows the sentence that acts on it, quoted as `lang` does.
pub(super) fn quoted(name: &str, lang: Lang) -> String {
    messages::name_after(lang, name)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use jarvis_protocol::{
        AlwaysOffer, Decision, Lang, PlannedCall, PluginId, ToolAsk, ToolCall, ToolCallId,
        ToolEffect,
    };
    use serde_json::json;

    use super::word;
    use crate::agent::PlanFacts;

    fn cancel(id: &str) -> PlannedCall {
        PlannedCall {
            call: ToolCall {
                id: ToolCallId::new(id),
                plugin_id: PluginId::new("jarvis.reminders"),
                tool: "reminders.cancel".to_owned(),
                arguments: json!({ "id": "r1" }),
                decision: Some(Decision::Ask),
                summary: Some("Annuler un rappel".to_owned()),
                label: None,
            },
            summary: "Annuler un rappel".to_owned(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: false,
                leaves: false,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Tool,
            connection: None,
        }
    }

    /// The cards and sentences of two cancels, only the first one named.
    fn worded(lang: Lang) -> ([PlannedCall; 2], [String; 2]) {
        let named = HashMap::from([(ToolCallId::new("c1"), "boire de l'eau".to_owned())]);
        let facts = PlanFacts {
            lang,
            untrusted_sources: &[],
            settings_now: &HashMap::new(),
            plugins_off: &HashMap::new(),
            named: &named,
            earlier_ids: &[],
            found: &[],
        };
        let mut calls = [cancel("c1"), cancel("c2")];
        let mut said = ["Annuler un rappel", "Annuler un rappel"].map(str::to_owned);
        word(&mut calls, &mut said, &facts);
        (calls, said)
    }

    #[test]
    fn the_card_and_the_sentence_say_which_reminder_goes() {
        let ([first, second], [said, other]) = worded(Lang::Fr);
        let named = "Annuler un rappel : « boire de l'eau »";
        assert_eq!(first.summary, named);
        assert_eq!(first.call.summary.as_deref(), Some(named));
        assert_eq!(said, named);
        // Not named: the card keeps its words.
        assert_eq!(second.summary, "Annuler un rappel");
        assert_eq!(other, "Annuler un rappel");
    }

    #[test]
    fn the_name_is_quoted_as_the_turns_language_does() {
        let ([first, _], _) = worded(Lang::En);
        assert_eq!(first.summary, "Annuler un rappel: “boire de l'eau”");
    }
}
