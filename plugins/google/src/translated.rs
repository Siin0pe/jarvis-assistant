//! What the translated actions of Docs and Slides send alike (ADR-0238).

use serde_json::{Map, Value, json};

pub(super) fn refused(reason: &str) -> String {
    format!("Nothing was done: {reason}.")
}

/// The arguments of an `update_…` tool: the file's id under `id_key`, and the
/// `batchUpdate` requests.
pub(super) fn update_request(id_key: &str, id: String, requests: Vec<Value>) -> Map<String, Value> {
    let mut out = Map::with_capacity(2);
    // A copy: the map owns its key.
    out.insert(id_key.to_owned(), Value::String(id));
    out.insert("requests".to_owned(), Value::Array(requests));
    out
}

/// A literal replacement that matches case, with no regular expression.
pub(super) fn replace_all_text(find: &str, replace: &str) -> Value {
    json!({
        "replaceAllText": {
            "containsText": { "text": find, "matchCase": true },
            "replaceText": replace,
        },
    })
}
