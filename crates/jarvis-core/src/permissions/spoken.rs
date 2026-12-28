//! The sentence Jarvis says before a step (ADR-0010, ADR-0079): « Je vais
//! supprimer a.txt, je le fais ? ». A file or a folder by its name; a setting
//! by its name and its new value in words; and a question at the end when a
//! card waits for the answer, a full stop when the step runs. Past
//! `ANNOUNCEMENT_CHARS`, Jarvis says only the names of the steps.

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PermissionReason, PlannedCall};

use crate::agent::PlanFacts;
use crate::listen::FLOW_CHARS;
use crate::settings_tool::{self, wording};

/// Longest announcement, in characters, Jarvis says whole: the bound past
/// which a transcript is a flow of speech (`FLOW_CHARS`,
/// `docs/rules/numbers.md`). Past it, Jarvis says the name of each step
/// (« Remplacer le texte sélectionné, je le fais ? »), and the detail stays
/// on the card (ADR-0106).
pub(super) const ANNOUNCEMENT_CHARS: usize = FLOW_CHARS;

/// « Je vais … » from the steps as they are said (`said`, one per call of
/// `calls`, in the same order), in the turn's language: every step is said
/// in it. Past `ANNOUNCEMENT_CHARS`, the names of the steps alone: each
/// tool's label, a step as it is said for a tool that declares none, or that
/// acts online or sends a mail: who gets a mail is said, or a « oui » would send it unheard.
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
                |change| wording::step(lang, &change),
            )
        })
        .collect();
    let (start, and) = match lang {
        Lang::En => ("I will", "and"),
        Lang::Fr => ("Je vais", "et"),
    };
    let asks = calls.iter().any(|planned| planned.needs_validation);
    let end = match (lang, asks) {
        (Lang::Fr, true) => ", je le fais ?",
        (Lang::En, true) => ", shall I?",
        (_, false) => ".",
    };
    let whole = format!("{start} {}{end}", joined(&steps, and));
    if whole.chars().count() <= ANNOUNCEMENT_CHARS {
        return whole;
    }
    let mut names: Vec<&str> = Vec::new();
    for (planned, said) in calls.iter().zip(said) {
        let name = planned
            .call
            .label
            .as_ref()
            .filter(|_| {
                let owner = planned.call.plugin_id.as_str();
                let sends = planned.reason == Some(PermissionReason::SendMail);
                !sends && !owner.starts_with(CONNECTION_OWNER_PREFIX)
            })
            .map_or(said.as_str(), |label| match lang {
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
            "Je vais supprimer a.txt, je le fais ?"
        );
        // One step asked is enough: the card waits for the whole plan.
        let mixed = [delete("Écrire b.txt"), asked(delete("Supprimer a.txt"))];
        assert_eq!(
            spoken(Lang::Fr, &mixed),
            "Je vais écrire b.txt et supprimer a.txt, je le fais ?"
        );
        assert_eq!(
            spoken(Lang::En, &[asked(set("memory", &json!(false)))]),
            "I will set the memory of my requests to off, shall I?"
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
        let end = " », je le fais ?";
        let fits = "a".repeat(ANNOUNCEMENT_CHARS - start.chars().count() - end.chars().count());
        let whole = spoken(Lang::Fr, &[replace(&format!("Remplacer « {fits} »"))]);
        assert_eq!(whole.chars().count(), ANNOUNCEMENT_CHARS);
        assert_eq!(whole, format!("{start}{fits}{end}"));
        // Past it, in either language, the name alone; the detail is on the
        // card.
        let long = replace(&format!("Remplacer « {fits}bbbbbbbbbb »"));
        assert_eq!(
            spoken(Lang::Fr, std::slice::from_ref(&long)),
            "Remplacer le texte sélectionné, je le fais ?"
        );
        assert_eq!(
            spoken(Lang::En, std::slice::from_ref(&long)),
            "Replace the selected text, shall I?"
        );
        // Each name once, and a step with no label as it is said.
        let other = asked(delete("Supprimer a.txt"));
        assert_eq!(
            spoken(Lang::Fr, &[long.clone(), long, other]),
            "Remplacer le texte sélectionné et supprimer a.txt, je le fais ?"
        );
    }

    #[test]
    fn past_its_bound_a_step_online_still_says_who_gets_it() {
        let to = ["quelqu.un@example.com"; 12].join(", ");
        let said = format!("Envoyer un mail à {to}");
        let owner = format!("{CONNECTION_OWNER_PREFIX}mail-1");
        let mut mail = asked(planned(&owner, "send_message", &said));
        mail.call.label = Some(ToolLabel {
            en: "Send an email".to_owned(),
            fr: "Envoyer un mail".to_owned(),
        });
        assert_eq!(spoken(Lang::Fr, &[mail]), format!("{said}, je le fais ?"));
        // The mail plugin's, too (ADR-0162).
        let mut plugins = asked(planned("jarvis.mail", "mail.send", &said));
        plugins.call.label = Some(ToolLabel {
            en: "Send a mail".to_owned(),
            fr: "Envoyer un mail".to_owned(),
        });
        plugins.reason = Some(PermissionReason::SendMail);
        assert_eq!(
            spoken(Lang::Fr, &[plugins]),
            format!("{said}, je le fais ?")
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
