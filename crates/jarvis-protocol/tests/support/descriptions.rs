//! What no description of a shipped tool may hold (ADR-0236): a phrase of a
//! user, or an order about another tool. Each plugin's tests include this file.

use serde_json::Value;

/// The words that make a sentence naming another tool an order.
const ORDERS: &[&str] = &[
    "ask", "call", "instead", "load", "never", "send", "then", "use",
];

/// Asserts it of every `description` of `tool`, its own and its arguments'.
pub(crate) fn assert_described(tool: &Value) {
    let name = tool["name"].as_str().expect("a tool's name");
    let mut texts = Vec::new();
    descriptions(tool, &mut texts);
    assert!(!texts.is_empty(), "{name} has no description");
    for text in texts {
        assert!(!quotes_a_user(text), "{name} quotes a user: {text}");
        for sentence in text.split(". ") {
            assert!(
                !orders_another_tool(name, sentence),
                "{name} orders another tool: {sentence}"
            );
        }
    }
}

fn descriptions<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                match field {
                    Value::String(text) if key == "description" => found.push(text),
                    _ => descriptions(field, found),
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                descriptions(item, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// A quoted sentence, an example of a request with its call, or French.
fn quotes_a_user(text: &str) -> bool {
    text.contains('«')
        || text.contains("\" → {")
        || text.chars().any(|each| "àâçéèêëîïôùûü".contains(each))
}

fn orders_another_tool(tool: &str, sentence: &str) -> bool {
    let words: Vec<&str> = sentence
        .split(|each: char| !(each.is_ascii_alphanumeric() || each == '_' || each == '.'))
        .map(|word| word.trim_matches('.'))
        .collect();
    words.iter().any(|&word| word != tool && names_a_tool(word))
        && words
            .iter()
            .any(|word| ORDERS.iter().any(|order| word.eq_ignore_ascii_case(order)))
}

/// `notes.list`, `outlook_list_events`, `get_draft`.
fn names_a_tool(word: &str) -> bool {
    let part = |part: &str| {
        part.len() > 1
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    };
    match word.split_once('.') {
        Some((namespace, name)) => part(namespace) && part(name),
        None => word.contains('_') && part(word),
    }
}
