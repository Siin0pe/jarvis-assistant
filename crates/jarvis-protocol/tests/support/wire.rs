//! Helpers shared by the wire contract tests, included with `#[path]`.

/// The `type` field of a serialized event or command.
#[expect(clippy::unwrap_used, reason = "test helper")]
pub(crate) fn type_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).unwrap()["type"]
        .as_str()
        .unwrap()
        .to_owned()
}
