//! The sentence Jarvis says before a step (ADR-0010, ADR-0079): « Je vais
//! supprimer a.txt, d'accord ? ». A file or a folder by its name; a setting
//! by its name and its new value in words; and a question at the end when a
//! card waits for the answer, a full stop when the step runs. Past
//! `ANNOUNCEMENT_CHARS`, Jarvis says only the names of the steps.

use jarvis_protocol::{Lang, PlannedCall};

use super::content;
use crate::agent::PlanFacts;
use crate::listen::FLOW_CHARS;
use crate::settings_tool::{self, wording};

/// Longest announcement, in characters, Jarvis says whole: the bound past
/// which a transcript is a flow of speech (`FLOW_CHARS`,
/// `docs/rules/numbers.md`). Past it, Jarvis says the name of each step
/// (« Remplacer le texte sélectionné, d'accord ? »), and the detail stays
/// on the card (ADR-0106).
pub(super) const ANNOUNCEMENT_CHARS: usize = FLOW_CHARS;

/// « Je vais … » from the steps as they are said (`said`, one per call of
/// `calls`, in the same order), in the turn's language: every step is said
/// in it. Past `ANNOUNCEMENT_CHARS`, the names of the steps alone: each
/// tool's label, a step as it is said for a tool that declares none.
pub(super) fn announcement(
    facts: &PlanFacts<'_>,
    calls: &[PlannedCall],
    said: &[String],
) -> String {
    let lang = facts.lang;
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
    let asks = calls.iter().any(|planned| planned.needs_validation);
    let end = match (lang, asks) {
        (Lang::Fr, true) => ", d'accord ?",
        (Lang::En, true) => ", all right?",
        (_, false) => ".",
    };
    let whole = format!("{start} {}{end}", joined(&steps, and));
    if whole.chars().count() <= ANNOUNCEMENT_CHARS {
        return whole;
    }
    // Folders that go with their content are counted: a « oui » must not
    // take more than what was heard (ADR-0130).
    let with_content = content::label();
    let folders = calls
        .iter()
        .filter(|planned| planned.call.label.as_ref() == Some(&with_content))
        .count();
    let folders = content::name(lang, folders);
    let mut names: Vec<&str> = Vec::new();
    for (planned, said) in calls.iter().zip(said) {
        let name = planned
            .call
            .label
            .as_ref()
            .map_or(said.as_str(), |label| match lang {
                _ if *label == with_content => folders.as_str(),
                Lang::Fr => label.fr.as_str(),
                Lang::En => label.en.as_str(),
            });
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let names: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(at, &name)| {
            if at == 0 {
                name.to_owned()
            } else {
                lowercase_first(name)
            }
        })
        .collect();
    format!("{}{end}", joined(&names, and))
}

/// `items` in one list: « a, b et c ».
fn joined(items: &[String], and: &str) -> String {
    match items.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {and} {last}", rest.join(", ")),
        None => String::new(),
    }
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

    use jarvis_protocol::{AlwaysOffer, CORE_PLUGIN, PluginId, ToolCall, ToolCallId, ToolLabel};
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
            plugins_off: &HashMap::new(),
            named: &HashMap::new(),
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
    fn past_its_bound_the_announcement_says_the_name_of_each_step() {
        let label = |fr: &str| ToolLabel {
            en: "Replace the selected text".to_owned(),
            fr: fr.to_owned(),
        };
        let replace = |said: &str| {
            let mut call = asked(planned("jarvis.writing", "writing.replace_selection", said));
            call.call.label = Some(label("Remplacer le texte sélectionné"));
            call
        };
        // At the bound, the sentence is said whole.
        let start = "Je vais remplacer « ";
        let end = " », d'accord ?";
        let fits = "a".repeat(ANNOUNCEMENT_CHARS - start.chars().count() - end.chars().count());
        let whole = spoken(Lang::Fr, &[replace(&format!("Remplacer « {fits} »"))]);
        assert_eq!(whole.chars().count(), ANNOUNCEMENT_CHARS);
        assert_eq!(whole, format!("{start}{fits}{end}"));
        // Past it, in either language, the name alone; the detail is on the
        // card.
        let long = replace(&format!("Remplacer « {fits}bbbbbbbbbb »"));
        assert_eq!(
            spoken(Lang::Fr, std::slice::from_ref(&long)),
            "Remplacer le texte sélectionné, d'accord ?"
        );
        assert_eq!(
            spoken(Lang::En, std::slice::from_ref(&long)),
            "Replace the selected text, all right?"
        );
        // Each name once, and a step with no label as it is said.
        let other = asked(delete("Supprimer a.txt"));
        assert_eq!(
            spoken(Lang::Fr, &[long.clone(), long, other]),
            "Remplacer le texte sélectionné et supprimer a.txt, d'accord ?"
        );
    }

    #[test]
    fn past_its_bound_the_announcement_still_says_that_folders_go_with_their_content() {
        let filled = |name: &str| {
            let mut call = asked(delete(&format!(
                "Supprimer {name}{}",
                content::suffix(Lang::Fr)
            )));
            call.call.label = Some(content::label());
            call
        };
        let long = "a".repeat(ANNOUNCEMENT_CHARS);
        assert_eq!(
            spoken(Lang::Fr, &[filled(&long)]),
            "Supprimer un dossier et tout ce qu'il contient, d'accord ?"
        );
        let three = [filled(&long), filled("Vacances"), filled("Photos")];
        assert_eq!(
            spoken(Lang::Fr, &three),
            "Supprimer 3 dossiers et tout ce qu'ils contiennent, d'accord ?"
        );
        assert_eq!(
            spoken(Lang::En, &three),
            "Delete 3 folders and everything in them, all right?"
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
        assert_eq!(
            spoken(Lang::En, &[off(), delete("Delete a.txt")]),
            "I will set the memory of my requests to off and delete a.txt."
        );
    }
}
