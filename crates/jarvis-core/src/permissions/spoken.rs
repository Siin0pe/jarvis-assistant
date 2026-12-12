//! The sentence Jarvis says before a step (ADR-0010, ADR-0079): « Je vais
//! supprimer a.txt, d'accord ? ». A file or a folder by its name; a setting
//! by its name and its new value in words; and a question at the end when a
//! card waits for the answer, a full stop when the step runs.

use jarvis_protocol::{Lang, PlannedCall};

use crate::agent::PlanFacts;
use crate::settings_tool::{self, wording};

/// « Je vais … » from the steps as they are said (`said`, one per call of
/// `calls`, in the same order). One language for the whole sentence, since
/// a voice reads it: English when the turn is and every step is a
/// `settings.set`, French otherwise (the other tools' templates are
/// French, ADR-0059).
pub(super) fn announcement(
    facts: &PlanFacts<'_>,
    calls: &[PlannedCall],
    said: &[String],
) -> String {
    let english = facts.lang == Lang::En
        && calls
            .iter()
            .all(|planned| settings_tool::is_set(&planned.call));
    let lang = if english { Lang::En } else { Lang::Fr };
    let steps: Vec<String> = calls
        .iter()
        .zip(said)
        .map(|(planned, said)| {
            let setting = settings_tool::is_set(&planned.call)
                .then(|| settings_tool::change(&planned.call.arguments).ok())
                .flatten();
            setting.map_or_else(
                || lowercase_first(said),
                |change| wording::step(lang, change.setting, &change.after),
            )
        })
        .collect();
    let (start, and) = match lang {
        Lang::En => ("I will", "and"),
        Lang::Fr => ("Je vais", "et"),
    };
    let joined = match steps.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {and} {last}", rest.join(", ")),
        None => String::new(),
    };
    let asks = calls.iter().any(|planned| planned.needs_validation);
    let end = match (lang, asks) {
        (Lang::Fr, true) => ", d'accord ?",
        (Lang::En, true) => ", all right?",
        (_, false) => ".",
    };
    format!("{start} {joined}{end}")
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use jarvis_protocol::{AlwaysOffer, CORE_PLUGIN, PluginId, ToolCall, ToolCallId};
    use serde_json::json;

    use super::*;

    fn planned(plugin: &str, tool: &str, summary: &str) -> PlannedCall {
        PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new(plugin),
                tool: tool.to_owned(),
                arguments: json!({}),
                decision: None,
                summary: None,
                label: None,
            },
            summary: summary.to_owned(),
            read_only: false,
            reason: None,
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
        }
    }

    /// The sentence of `calls`, each said as its summary.
    fn spoken(lang: Lang, calls: &[PlannedCall]) -> String {
        let facts = PlanFacts {
            lang,
            untrusted_sources: &[],
            settings_now: &HashMap::new(),
        };
        let said: Vec<String> = calls.iter().map(|call| call.summary.clone()).collect();
        announcement(&facts, calls, &said)
    }

    fn set(key: &str, value: &serde_json::Value) -> PlannedCall {
        let mut set = planned(CORE_PLUGIN, "settings.set", "Changer un réglage");
        set.call.arguments = json!({ "key": key, "value": value });
        set
    }

    fn delete(said: &str) -> PlannedCall {
        planned("jarvis.files", "files.delete", said)
    }

    fn asked(mut call: PlannedCall) -> PlannedCall {
        call.needs_validation = true;
        call
    }

    #[test]
    fn announces_the_steps_in_one_sentence() {
        assert_eq!(
            spoken(Lang::Fr, &[delete("Supprimer a.txt")]),
            "Je vais supprimer a.txt."
        );
        let three = ["Supprimer a.txt", "Écrire b.txt", "Envoyer le mail"].map(delete);
        assert_eq!(
            spoken(Lang::Fr, &three),
            "Je vais supprimer a.txt, écrire b.txt et envoyer le mail."
        );
    }

    #[test]
    fn a_step_that_waits_for_an_answer_ends_on_a_question() {
        assert_eq!(
            spoken(Lang::Fr, &[asked(delete("Supprimer a.txt"))]),
            "Je vais supprimer a.txt, d'accord ?"
        );
        // One step asked is enough: the card waits for the whole plan.
        let mixed = [delete("Écrire b.txt"), asked(delete("Supprimer a.txt"))];
        assert_eq!(
            spoken(Lang::Fr, &mixed),
            "Je vais écrire b.txt et supprimer a.txt, d'accord ?"
        );
        assert_eq!(
            spoken(Lang::En, &[asked(set("memory", &json!(false)))]),
            "I will set the memory of my requests to off, all right?"
        );
    }

    #[test]
    fn a_setting_is_said_by_its_name_and_new_value() {
        let delay = set("followUpMs", &json!(30_000));
        assert_eq!(
            spoken(Lang::Fr, &[delay]),
            "Je vais passer le réglage écoute après une réponse à 30 secondes."
        );
        let keys = set("shortcutStop", &json!("Control+Shift+KeyS"));
        assert_eq!(
            spoken(Lang::Fr, &[keys]),
            "Je vais passer le réglage raccourci d'arrêt à Ctrl+Maj+S."
        );
    }

    #[test]
    fn announces_a_plan_in_one_language() {
        let off = || set("memory", &json!(false));
        assert_eq!(
            spoken(Lang::En, &[off(), off()]),
            "I will set the memory of my requests to off \
             and set the memory of my requests to off."
        );
        // A plugin's template is French: so is the whole sentence.
        assert_eq!(
            spoken(Lang::En, &[off(), delete("Supprimer a.txt")]),
            "Je vais passer le réglage mémoire de mes demandes à désactivé \
             et supprimer a.txt."
        );
    }
}
