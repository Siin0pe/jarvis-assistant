//! What the user is told of a call that changes something, once it ended
//! (ADR-0132): « Rappel annulé : « appeler le garage » ». The words come from
//! the tool's declaration and the call the gate reviewed, never from the
//! model's answer, so they hold when the answer is wrong.

use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, Lang, PermissionReason, ToolCall, ToolEffect, ToolLabel, ToolOutcome,
    ToolRules,
};

use super::assess::brief;
use super::{content, named_card, sending_card};
use crate::messages;
use crate::{account_tool, connections_tool, memory_tool, settings_tool};

/// The receipt of `call`, which ended as `outcome`, in `lang`: what was done,
/// else the step that was not. `name` is the object the call names by its id
/// alone, when a listing gave it. `None` for a tool that changes nothing, and
/// for a lookup of a connection Jarvis knows.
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
    let sends = confirm.as_ref().is_some_and(|confirm| {
        matches!(
            confirm.reason,
            PermissionReason::OnlineIrreversible | PermissionReason::SendMail
        )
    });
    // A lookup of a server Jarvis knows (`connections/words.rs`).
    if online && receipt.is_none() {
        return None;
    }
    let own = connections_tool::receipt(call, done, lang)
        .or_else(|| account_tool::receipt(call, done, lang))
        .or_else(|| memory_tool::receipt(call, done, lang));
    if let Some(said) = own {
        return Some(said);
    }
    // A mail names who gets it, as its card did. Of a server Jarvis does not
    // know (no label), a `to` may be anything's: nothing says it is a mail.
    let mail = (sends && rules.label.is_some())
        .then(|| sending_card::mail_of(call, lang))
        .flatten();
    if let Some(mail) = mail {
        if !done {
            return Some(mail);
        }
        // « Mail envoyé à … », in the tool's own words.
        return Some(match (receipt, sending_card::recipients_of(call)) {
            (Some(own), Some(to)) => sent(own.get(lang), &to, lang),
            _ => finished(&mail, lang),
        });
    }
    let step = step(call, rules, name, lang);
    if !done {
        return Some(step);
    }
    if let Some(template) = receipt {
        let mut said = brief(template.get(lang), &call.arguments, &rules.paths);
        if content::approved(call, rules) {
            said = messages::with_content(lang, &said);
        }
        if let Some(name) = name {
            said.push_str(&named_card::quoted(name, lang));
        }
        return Some(said);
    }
    Some(settings_tool::changed(call, lang).unwrap_or_else(|| finished(&step, lang)))
}

/// `done`, what was done with a mail, and who got it.
fn sent(done: &str, to: &str, lang: Lang) -> String {
    messages::receipt_sent(lang, done, to)
}

/// `step`, once done, for a call with no receipt of its own.
fn finished(step: &str, lang: Lang) -> String {
    messages::receipt_done(lang, step)
}

/// The step as its card names it, a file by its name, else the tool's label,
/// else words: never the tool's name, which means nothing to the user.
fn step(call: &ToolCall, rules: &ToolRules, name: Option<&str>, lang: Lang) -> String {
    // The object is given by a value the user may not know, a plugin's
    // identifier (`plugins.enable`): its name says it, not the summary.
    if let (Some(name), Some(label), true) = (name, &rules.label, rules.ids.is_empty()) {
        return format!(
            "{}{}",
            labelled(label, lang),
            named_card::quoted(name, lang)
        );
    }
    if let Some(template) = &rules.summary {
        let mut step = brief(template.get(lang), &call.arguments, &rules.paths);
        if content::approved(call, rules) {
            step = messages::with_content(lang, &step);
        }
        if let Some(name) = name {
            step.push_str(&named_card::quoted(name, lang));
        }
        return step;
    }
    let online = call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX);
    // A connection's card may name the tool.
    if let Some(summary) = call
        .summary
        .as_ref()
        .filter(|said| !online && **said != call.tool)
    {
        return summary.clone();
    }
    let local = matches!(
        &rules.effect,
        ToolEffect::Changes {
            receipt: Some(template),
            ..
        } if template.get(Lang::En) == messages::local_action_done(Lang::En)
    );
    match &rules.label {
        Some(label) => labelled(label, lang).to_owned(),
        None if online && !local => messages::action_online(lang),
        None => messages::action_unknown(lang),
    }
}

fn labelled(label: &ToolLabel, lang: Lang) -> &str {
    label.get(lang)
}

#[cfg(test)]
mod tests;
