//! A folder deleted with its content (ADR-0130): the argument in which the
//! gate tells the tool that the user approved it, and the words the card,
//! Jarvis's sentence and the receipt add for it.

use jarvis_protocol::{ToolCall, ToolLabel, ToolRules};
use serde_json::Value;

use crate::messages;

/// Writes in `call` whether the user is asked for the folder's content too
/// (`filled`), over whatever the model sent: a folder filled since, by an
/// earlier call of the same step even, is not deleted as an empty one.
pub(super) fn write(call: &mut ToolCall, rules: &ToolRules, filled: bool) {
    if let Some(key) = key(rules)
        && let Some(arguments) = call.arguments.as_object_mut()
    {
        arguments.insert(key.to_owned(), Value::Bool(filled));
    }
}

/// Whether `call`, as the gate reviewed it, deletes a folder with its content.
pub(super) fn approved(call: &ToolCall, rules: &ToolRules) -> bool {
    key(rules)
        .and_then(|key| call.arguments.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The key `contentBy` names: one of the arguments' own (`validate`).
fn key(rules: &ToolRules) -> Option<&str> {
    rules.content_by.as_deref()?.strip_prefix('/')
}

/// The step's name, in place of the tool's label: that one does not say that
/// the content goes too.
pub(super) fn label() -> ToolLabel {
    messages::label(messages::delete_folder)
}

/// Whether the gate named `call` so: the user is asked for a folder and its
/// content, whatever other reason the card gives (a protected folder).
pub(super) fn is_named(call: &ToolCall) -> bool {
    call.label.as_ref() == Some(&label())
}
