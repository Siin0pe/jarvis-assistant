//! The email address of a person in a call to a connection: a recipient, a
//! guest. It comes from the user, typed or said aloud, from what Jarvis
//! remembers of them, or from a tool (the mail to answer). What the model
//! wrote itself does not count: it filled in `test@example.com` (JAR-489).

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, ChatMessage, ToolCall, ToolContent};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization as _;

use super::named::names_whole;

/// How « @ » is said, in French and in English.
const SAID_AT: [&str; 3] = ["arobase", "arrobase", "at"];

/// How the other signs of an address are said.
const SAID_SIGNS: [&str; 5] = ["point", "dot", "tiret", "dash", "underscore"];

/// Whether `call`, to a connection, holds an email address that `messages`
/// give nowhere.
pub(super) fn made_up(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX)
        && holds_unknown(&call.arguments, messages)
}

/// Whether a text of `value`, at any depth, is an address `messages` do not
/// give. An address inside a longer text (a mail's body) is no recipient.
fn holds_unknown(value: &Value, messages: &[ChatMessage]) -> bool {
    match value {
        Value::String(text) => {
            address(text).is_some_and(|address| !messages.iter().any(|m| gives(m, &address)))
        }
        Value::Array(items) => items.iter().any(|item| holds_unknown(item, messages)),
        Value::Object(fields) => fields.values().any(|field| holds_unknown(field, messages)),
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

/// Whether `message` gives `address`.
fn gives(message: &ChatMessage, address: &str) -> bool {
    match message {
        ChatMessage::User(parts) => parts.iter().any(|part| match part {
            ToolContent::Text { text } => names_whole(text, address) || says(text, address),
            ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
        }),
        ChatMessage::System(text) | ChatMessage::Tool { text, .. } => names_whole(text, address),
        ChatMessage::Assistant { .. } => false,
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
    if !words().any(|word| SAID_AT.contains(&word)) {
        return false;
    }
    let said: String = words()
        .filter(|word| !SAID_AT.contains(word) && !SAID_SIGNS.contains(word))
        .flat_map(letters)
        .collect();
    said.contains(&letters(address).collect::<String>())
}

/// The letters and digits of `text`, without their accents.
fn letters(text: &str) -> impl Iterator<Item = char> {
    text.nfd().filter(|c| c.is_alphanumeric())
}

#[cfg(test)]
mod tests;
