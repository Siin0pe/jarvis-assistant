//! The e-mail address of a person in a call to a connection, or to a plugin's
//! tool that reaches someone: a recipient, a guest. It comes from the user, typed or
//! said aloud, or from a tool (the mail to answer). The context of a request,
//! what Jarvis remembers included, does not give one: it is no word the user
//! says now (ADR-0240). What the model
//! writes while it answers does not count: it filled in `test@example.com`
//! (JAR-489). An earlier answer does: the user read the address there and
//! went on (« celle avec un u »), and the results of that turn's tools are
//! no longer in the messages (JAR-488).

use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, CardField, CardFieldKind, ChatMessage, ToolCall, ToolContent,
};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization as _;

use super::named::names_whole;
use crate::agent::prompt::{is_attached_paths, is_request};

mod en;
mod fr;

/// The arguments that name who an action reaches, for a plugin's tool with no
/// `people` field.
const RECIPIENTS: [&str; 2] = ["to", "cc"];

/// Why a call may not run for who it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotGiven {
    /// An address that `messages` give nowhere.
    NobodyGave,
    /// A declared `people` field is missing, empty or unreadable.
    UnreadablePeople,
}

/// Why `call` may not run: a connection checks every address it holds, a
/// plugin tool checks its declared `people` fields, one of which must name
/// someone when marked `required`, or `to`/`cc` when it changes something off
/// the computer with no such field (`goes_out`).
pub(super) fn refusal(
    call: &ToolCall,
    goes_out: bool,
    card: &[CardField],
    messages: &[ChatMessage],
) -> Option<NotGiven> {
    let request = messages.iter().rposition(is_request).unwrap_or(0);
    let earlier = &messages[..request];
    let known = |address: &str| {
        earlier.iter().any(|m| answered(m, address)) || messages.iter().any(|m| gives(m, address))
    };
    if call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX) {
        return holds_unknown(&call.arguments, &known).then_some(NotGiven::NobodyGave);
    }
    let people: Vec<&CardField> = card
        .iter()
        .filter(|field| field.kind == CardFieldKind::People)
        .collect();
    if !people.is_empty() {
        let required = people.iter().any(|field| field.required);
        let mut named = false;
        for field in people {
            let Some(value) = call.arguments.pointer(&field.at) else {
                continue;
            };
            if matches!(value, Value::Array(items) if items.is_empty()) {
                continue;
            }
            if !readable_people(value) {
                return Some(NotGiven::UnreadablePeople);
            }
            if lists_unknown(value, &known) {
                return Some(NotGiven::NobodyGave);
            }
            named = true;
        }
        return (required && !named).then_some(NotGiven::UnreadablePeople);
    }
    (goes_out
        && RECIPIENTS
            .iter()
            .filter_map(|&name| call.arguments.get(name))
            .any(|recipients| lists_unknown(recipients, &known)))
    .then_some(NotGiven::NobodyGave)
}

/// `refusal` for a call with no card declaration, which tests use.
#[cfg(test)]
pub(super) fn made_up(call: &ToolCall, goes_out: bool, messages: &[ChatMessage]) -> bool {
    refusal(call, goes_out, &[], messages).is_some()
}

/// Whether `written`, a model's words about `source`, holds an address that
/// `source` does not name: in a tool's result, it would pass for one a tool
/// found.
pub(in crate::agent) fn adds_address(written: &str, source: &str) -> bool {
    // « = » and « | » are trimmed, never split at: a local part may hold them.
    let around = |c: char| ".!?'’“”„…–—«»*`[]{}=|".contains(c);
    listed(written).any(|word| {
        word.split(':')
            .map(|word| word.trim_matches(around))
            .any(|word| word.contains('@') && !names_whole(source, word))
    })
}

/// Whether a `people` field holds one or more readable addresses in text or
/// in a non-empty list of readable people.
fn readable_people(value: &Value) -> bool {
    match value {
        Value::String(text) => has_address(text),
        Value::Array(items) => !items.is_empty() && items.iter().all(readable_person),
        _ => false,
    }
}

/// Whether a list item of a `people` field is a readable text with an
/// address, or an object with an optional name and one address in `email`.
fn readable_person(value: &Value) -> bool {
    match value {
        Value::String(text) => has_address(text),
        Value::Object(fields) => {
            let known = fields.keys().all(|key| key == "name" || key == "email");
            let name = fields.get("name").is_none_or(Value::is_string);
            let email = fields
                .get("email")
                .and_then(Value::as_str)
                .is_some_and(single_address);
            known && name && email
        }
        _ => false,
    }
}

/// Whether `text` is one bare address: a quoted local part or a second address
/// in the same element is refused, as the plugin will refuse it.
fn single_address(text: &str) -> bool {
    let text = text.trim();
    text.matches('@').count() == 1
        && !text.contains(|c: char| c.is_whitespace() || ",;<>\"()".contains(c))
        && address(text).is_some()
}

/// Whether `text` holds at least one address.
fn has_address(text: &str) -> bool {
    listed(text).any(|word| address(&word).is_some())
}

/// Whether a text of `value`, at any depth, lists an address that is not
/// `known`: a plugin takes its recipients as one text or as several.
fn lists_unknown(value: &Value, known: &dyn Fn(&str) -> bool) -> bool {
    match value {
        Value::String(text) => listed(text).any(|address| !known(&address)),
        Value::Array(items) => items.iter().any(|item| lists_unknown(item, known)),
        Value::Object(fields) => fields.values().any(|field| lists_unknown(field, known)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Every word of `text` that holds an « @ », lowercase: « Paul
/// <paul@example.com>, lea@example.com » gives both addresses. A word that
/// is no address is checked too, so none slips through.
fn listed(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| c.is_whitespace() || ",;<>()\"".contains(c))
        .filter(|word| word.contains('@'))
        .map(str::to_lowercase)
}

/// Whether a text of `value`, at any depth, is an address that is not
/// `known`. An address inside a longer text (a mail's body) is no recipient.
fn holds_unknown(value: &Value, known: &dyn Fn(&str) -> bool) -> bool {
    match value {
        Value::String(text) => address(text).is_some_and(|address| !known(&address)),
        Value::Array(items) => items.iter().any(|item| holds_unknown(item, known)),
        Value::Object(fields) => fields.values().any(|field| holds_unknown(field, known)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

/// The address `text` is, alone or as « Paul <paul@example.com> », lowercase.
fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let bare = text
        .strip_suffix('>')
        .and_then(|text| text.rsplit_once('<'))
        .map_or(text, |(_name, address)| address);
    let (name, domain) = bare.split_once('@')?;
    let whole = !name.is_empty() && !domain.is_empty() && !bare.contains(char::is_whitespace);
    whole.then(|| bare.to_lowercase())
}

/// Whether `message` is an answer that shows `address`.
fn answered(message: &ChatMessage, address: &str) -> bool {
    matches!(message, ChatMessage::Assistant { text, .. } if names_whole(text, address))
}

/// Whether `message` gives `address`.
fn gives(message: &ChatMessage, address: &str) -> bool {
    match message {
        ChatMessage::User(parts) => parts.iter().any(|part| match part {
            ToolContent::Text { text } => {
                !is_attached_paths(text) && (names_whole(text, address) || says(text, address))
            }
            ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
        }),
        ChatMessage::System(text) | ChatMessage::Tool { text, .. } => names_whole(text, address),
        ChatMessage::Context(_) | ChatMessage::Assistant { .. } => false,
    }
}

/// Whether `text` says `address` aloud: « paul point martin arobase example
/// point com ». The recognition may cut a name in two, so only the letters
/// and digits are compared.
fn says(text: &str, address: &str) -> bool {
    let text = text.to_lowercase();
    let words = || {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
    };
    if !words().any(is_at_word) {
        return false;
    }
    let said: String = words()
        .filter(|word| !is_at_word(word) && !is_sign_word(word))
        .flat_map(letters)
        .collect();
    said.contains(&letters(address).collect::<String>())
}

/// Whether `word` says « @ » in either language.
fn is_at_word(word: &str) -> bool {
    fr::SAID_AT.contains(&word) || en::SAID_AT.contains(&word)
}

/// Whether `word` says another sign of an address in either language.
fn is_sign_word(word: &str) -> bool {
    fr::SAID_SIGNS.contains(&word) || en::SAID_SIGNS.contains(&word)
}

/// The letters and digits of `text`, without their accents.
fn letters(text: &str) -> impl Iterator<Item = char> {
    text.nfd().filter(|c| c.is_alphanumeric())
}

#[cfg(test)]
mod tests;
