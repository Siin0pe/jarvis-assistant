//! What the user is told of a call that changes something, once it ended
//! (ADR-0132): « Rappel annulé : « appeler le garage » ». The words come from
//! the tool's declaration and the call the gate reviewed, never from the
//! model's answer, so they hold when the answer is wrong.

use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, Lang, PermissionReason, ToolCall, ToolEffect, ToolOutcome, ToolRules,
};

use super::assess::brief;
use super::{named_card, sending_card};
use crate::{connections_tool, settings_tool};

/// The receipt of `call`, which ended as `outcome`, in `lang`: what was done,
/// else the step that was not. `name` is the object the call names by its id
/// alone, when a listing gave it. `None` for a tool that changes nothing, and
/// for a connection's that is named as a lookup.
pub(super) fn receipt(
    call: &ToolCall,
    rules: &ToolRules,
    outcome: ToolOutcome,
    name: Option<&str>,
    lang: Lang,
) -> Option<String> {
    let ToolEffect::Changes { receipt, confirm } = &rules.effect else {
        return None;
    };
    let done = outcome == ToolOutcome::Done;
    let online = call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX);
    let sends = confirm
        .as_ref()
        .is_some_and(|confirm| confirm.reason == PermissionReason::OnlineIrreversible);
    if online && !sends && looks_up(&call.tool) {
        return None;
    }
    if let Some(said) = connections_tool::receipt(call, done, lang) {
        return Some(said);
    }
    let step = if online {
        sending_card::step(call, sends, lang)
    } else {
        step(call, rules, name, lang)
    };
    if !done {
        return Some(step);
    }
    if let Some(template) = receipt {
        let mut said = brief(template.get(lang), &call.arguments, &rules.paths);
        if let Some(name) = name {
            said.push_str(&named_card::quoted(name, lang));
        }
        return Some(said);
    }
    Some(
        settings_tool::changed(call, lang).unwrap_or_else(|| match lang {
            Lang::Fr => format!("Fait : {step}"),
            Lang::En => format!("Done: {step}"),
        }),
    )
}

/// The first words of a tool that only looks something up.
const LOOKUPS: [&str; 8] = [
    "get", "list", "search", "read", "find", "fetch", "query", "view",
];

/// Whether `tool`, a connection's, is named as a lookup: `search_threads`,
/// `listEvents`. The server's word, trusted for the receipt alone, never for
/// a permission (`connections/policy.rs`).
fn looks_up(tool: &str) -> bool {
    let first = tool
        .split(|letter: char| !letter.is_ascii_lowercase())
        .next()
        .unwrap_or_default();
    LOOKUPS.contains(&first)
}

/// The step as its card names it, a file by its name, else the tool's label,
/// else words: never the tool's name, which means nothing to the user.
fn step(call: &ToolCall, rules: &ToolRules, name: Option<&str>, lang: Lang) -> String {
    if let Some(template) = &rules.summary {
        let mut step = brief(template.get(lang), &call.arguments, &rules.paths);
        if let Some(name) = name.filter(|_| !rules.ids.is_empty()) {
            step.push_str(&named_card::quoted(name, lang));
        }
        return step;
    }
    if let Some(summary) = call.summary.as_ref().filter(|said| **said != call.tool) {
        return summary.clone();
    }
    match (&rules.label, lang) {
        (Some(label), Lang::Fr) => label.fr.clone(),
        (Some(label), Lang::En) => label.en.clone(),
        (None, Lang::Fr) => "Une action".to_owned(),
        (None, Lang::En) => "An action".to_owned(),
    }
}

#[cfg(test)]
mod tests;
