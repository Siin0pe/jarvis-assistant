//! The words of a `settings.set` on the plan and its card (JAR-214): the
//! setting's name, the value in use and the new one, in the turn's language,
//! where the tool's template could only show the key and the raw value; and
//! the sentence that announces the plan's steps.

use jarvis_protocol::{AlwaysOffer, Lang, PlannedCall};

use crate::agent::PlanFacts;
use crate::settings_tool::{self, Setting, wording};

/// Rewrites each `settings.set` of `calls` for the user.
pub(super) fn word(calls: &mut [PlannedCall], facts: &PlanFacts<'_>) {
    for planned in calls {
        let Some((setting, text)) = question(facts.lang, planned, facts) else {
            continue;
        };
        planned.call.summary = Some(text.clone());
        planned.summary = text;
        // What « always » keeps: the setting, under its name.
        planned.value = (planned.always != AlwaysOffer::Never)
            .then(|| wording::name(facts.lang, setting).to_owned());
    }
}

/// The setting `planned` changes and the question about it in `lang`; `None`
/// for any other call (the gate already refused a change it cannot read).
fn question(
    lang: Lang,
    planned: &PlannedCall,
    facts: &PlanFacts<'_>,
) -> Option<(&'static Setting, String)> {
    if !settings_tool::is_set(&planned.call) {
        return None;
    }
    let change = settings_tool::change(&planned.call.arguments).ok()?;
    let now = facts.settings_now.get(&planned.call.id);
    let text = wording::question(lang, change.setting, &change.after, now);
    Some((change.setting, text))
}

/// « Je vais … » from the summaries: « Je vais supprimer a.txt et envoyer
/// le mail. ». One language for the whole sentence, since a voice reads it:
/// English when the turn is and every step is worded in it, French
/// otherwise, the settings' steps too (the other tools' templates are
/// French). The card keeps the turn's language.
pub(super) fn announcement(facts: &PlanFacts<'_>, calls: &[PlannedCall]) -> String {
    let english = facts.lang == Lang::En
        && calls
            .iter()
            .all(|planned| settings_tool::is_set(&planned.call));
    let (lang, start, and) = if english {
        (Lang::En, "I will", "and")
    } else {
        (Lang::Fr, "Je vais", "et")
    };
    let steps: Vec<String> = calls
        .iter()
        .map(|planned| {
            // The summary is in the turn's language already.
            let reworded = (lang != facts.lang)
                .then(|| question(lang, planned, facts))
                .flatten();
            lowercase_first(reworded.as_ref().map_or(&planned.summary, |(_, text)| text))
        })
        .collect();
    let joined = match steps.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {and} {last}", rest.join(", ")),
        None => String::new(),
    };
    format!("{start} {joined}.")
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

    use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolCall, ToolCallId};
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
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
        }
    }

    fn spoken(lang: Lang, calls: &[PlannedCall]) -> String {
        let facts = PlanFacts {
            lang,
            untrusted_sources: &[],
            settings_now: &HashMap::new(),
        };
        announcement(&facts, calls)
    }

    fn set(summary: &str) -> PlannedCall {
        let mut set = planned(CORE_PLUGIN, "settings.set", summary);
        set.call.arguments = json!({ "key": "memory", "value": false });
        set
    }

    fn delete(summary: &str) -> PlannedCall {
        planned("jarvis.files", "files.delete", summary)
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
    fn announces_a_plan_in_one_language() {
        let english = "Change a setting, memory of my requests: off";
        assert_eq!(
            spoken(Lang::En, &[set(english), set(english)]),
            "I will change a setting, memory of my requests: off \
             and change a setting, memory of my requests: off."
        );
        // A plugin's template is French: so is the whole sentence.
        assert_eq!(
            spoken(Lang::En, &[set(english), delete("Supprimer a.txt")]),
            "Je vais changer un réglage, mémoire de mes demandes : désactivé \
             et supprimer a.txt."
        );
    }
}
