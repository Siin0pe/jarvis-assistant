//! The sentence Jarvis says before a step (ADR-0010, ADR-0079): « Je vais
//! supprimer a.txt, je le fais ? ». A file or a folder by its name; a setting
//! by its name and its new value in words; and a question at the end when a
//! card waits for the answer, a full stop when the step runs. Past
//! `ANNOUNCEMENT_CHARS`, Jarvis says only the names of the steps.

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall};

use super::content;
use crate::agent::PlanFacts;
use crate::listen::FLOW_CHARS;
use crate::messages;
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
/// acts online, sends a mail or deletes a folder with its content: who gets a
/// mail Jarvis knows to be one and which folder goes are said, or a « oui »
/// would accept them unheard (ADR-0130).
pub(super) fn announcement(
    facts: &PlanFacts<'_>,
    calls: &[PlannedCall],
    said: &[String],
    keeps_recipients: &dyn Fn(&ToolCall) -> bool,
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
    let asks = calls.iter().any(|planned| planned.needs_validation);
    let end = if asks {
        messages::plan_ask(lang)
    } else {
        ".".to_owned()
    };
    let whole = |steps: &[String]| {
        let mut whole = messages::plan_start(lang, &messages::joined(lang, steps));
        whole.push_str(&end);
        whole
    };
    let warnings = bin_warnings(lang, calls);
    // The warning is not counted: it must not hide what the others act on.
    if whole(&steps).chars().count() <= ANNOUNCEMENT_CHARS {
        let warned: Vec<String> = steps
            .into_iter()
            .zip(&warnings)
            .map(|(step, warning)| step + warning)
            .collect();
        return whole(&warned);
    }
    let mut names: Vec<(&str, &str)> = Vec::new();
    for ((planned, said), warning) in calls.iter().zip(said).zip(&warnings) {
        let name = planned
            .call
            .label
            .as_ref()
            .filter(|_| {
                let owner = planned.call.plugin_id.as_str();
                !(keeps_recipients(&planned.call)
                    || content::is_named(&planned.call)
                    || owner.starts_with(CONNECTION_OWNER_PREFIX))
            })
            .map_or(said.as_str(), |label| label.get(lang));
        // Two folders of one name are two folders: each is said.
        if content::is_named(&planned.call) || !names.iter().any(|(known, _)| *known == name) {
            names.push((name, warning));
        }
    }
    let names: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(at, &(name, warning))| {
            let mut name = if at == 0 {
                name.to_owned()
            } else {
                lowercase_first(name)
            };
            name.push_str(warning);
            name
        })
        .collect();
    format!("{}{end}", messages::joined(lang, &names))
}

/// What to add after each of `calls`: that the recycle bin may not keep a
/// folder deleted with its content (ADR-0130), once after folders that follow
/// each other and never after another step, else nothing. In the same
/// sentence: a second one would send the card to the screen (ADR-0106).
fn bin_warnings(lang: Lang, calls: &[PlannedCall]) -> Vec<String> {
    let filled = |planned: &PlannedCall| content::is_named(&planned.call);
    let next = calls.iter().skip(1).map(Some).chain([None]);
    calls
        .iter()
        .zip(next)
        .map(|(planned, next)| {
            if filled(planned) && !next.is_some_and(filled) {
                messages::lost_without_bin(lang)
            } else {
                String::new()
            }
        })
        .collect()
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

    use jarvis_protocol::{
        AlwaysOffer, CORE_PLUGIN, PluginId, ToolAsk, ToolCall, ToolCallId, ToolEffect, ToolLabel,
    };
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
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Default,
            },
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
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
            earlier_ids: &[],
            found: &[],
        };
        let said: Vec<String> = calls.iter().map(|call| call.summary.clone()).collect();
        announcement(&facts, calls, &said, &|call| {
            call.plugin_id.as_str() == "jarvis.mail"
        })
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
        let label = |fr: &str| ToolLabel::en_fr("Replace the selected text", fr);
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
        mail.call.label = Some(ToolLabel::en_fr("Send an email", "Envoyer un mail"));
        assert_eq!(spoken(Lang::Fr, &[mail]), format!("{said}, je le fais ?"));
        // The mail plugin's, too (ADR-0162).
        let mut plugins = asked(planned("jarvis.mail", "mail.send", &said));
        plugins.call.label = Some(ToolLabel::en_fr("Send a mail", "Envoyer un mail"));
        assert_eq!(
            spoken(Lang::Fr, &[plugins]),
            format!("{said}, je le fais ?")
        );
    }

    /// The deletion of a folder with its content, said as `said`.
    fn filled(said: &str) -> PlannedCall {
        let mut call = asked(delete(said));
        call.call.label = Some(content::label());
        call
    }

    #[test]
    fn the_bins_warning_follows_the_folders_and_no_other_step() {
        let photos = || filled("Supprimer Photos et tout ce qu'il contient");
        let note = || asked(delete("Supprimer a.txt"));
        assert_eq!(
            spoken(Lang::Fr, &[photos(), photos(), note()]),
            "Je vais supprimer Photos et tout ce qu'il contient, supprimer Photos et tout ce \
             qu'il contient, définitivement si la corbeille est désactivée ou trop petite et \
             supprimer a.txt, je le fais ?"
        );
        let photos = filled("Delete Photos and everything in it");
        assert_eq!(
            spoken(Lang::En, &[photos]),
            "I will delete Photos and everything in it, for good if the recycle bin is off or \
             too small, shall I?"
        );
    }

    #[test]
    fn the_bins_warning_does_not_hide_the_name_of_another_step() {
        let file = format!("Supprimer {}", "a".repeat(100));
        let photos = filled("Supprimer Photos et tout ce qu'il contient");
        let said = spoken(Lang::Fr, &[photos, asked(delete(&file))]);
        assert!(said.chars().count() > ANNOUNCEMENT_CHARS, "{said}");
        assert!(said.contains(&lowercase_first(&file)), "{said}");
    }

    #[test]
    fn past_its_bound_each_folder_deleted_with_its_content_is_still_named() {
        let filled = |name: &str| filled(&format!("Supprimer {name} et tout ce qu'il contient"));
        let long = "a".repeat(ANNOUNCEMENT_CHARS);
        // Two folders of one name, in two places, are both said.
        let calls = [filled(&long), filled("Photos"), filled("Photos")];
        assert_eq!(
            spoken(Lang::Fr, &calls),
            format!(
                "Supprimer {long} et tout ce qu'il contient, supprimer Photos et tout ce qu'il \
                 contient et supprimer Photos et tout ce qu'il contient, définitivement si la \
                 corbeille est désactivée ou trop petite, je le fais ?"
            )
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
