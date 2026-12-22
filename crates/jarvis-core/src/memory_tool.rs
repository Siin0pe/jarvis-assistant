//! The core tool `memory.remember` (EF-29): the model keeps a
//! lasting preference the user states during a turn (« je préfère les
//! réponses courtes », « appelle-moi Alex »), so that later conversations
//! know it. The agent loop offers and runs it, the permission gate refuses
//! what it cannot read and asks a card after text from outside (ADR-0030),
//! the orchestrator stores it and says what it kept.
//!
//! The model can never write anything but a preference: the arguments are a
//! single bounded `text`, kept with
//! [`MemoryKind::Preference`](jarvis_protocol::MemoryKind::Preference)
//! through the existing [`MemoryStore`](jarvis_protocol::MemoryStore) port.

use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{CORE_PLUGIN, CoreToolName, MEMORY_ITEM_MAX_BYTES, ToolCall, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::Instrument;

/// Name of the core tool that remembers a preference.
pub(crate) const MEMORY_REMEMBER: &str = CoreToolName::MemoryRemember.as_str();

/// Longest preference the model may remember, in characters of UTF-8.
///
/// A preference is a short sentence of the user's words, and the
/// longest request kept is [`MEMORY_ITEM_MAX_BYTES`] bytes. The byte limit also applies, so
/// that four recalled items still fit the system prompt's budget whatever
/// the script.
pub(crate) const PREFERENCE_MAX_CHARS: usize = 300;

/// The arguments of `memory.remember`, parsed strictly: the model's output
/// is untrusted (ADR-0007). Flat, with one field, as [`spec`] declares it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RememberArgs {
    /// The preference, about the user in the third person.
    text: String,
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: MEMORY_REMEMBER.to_owned(),
        description: "Remember a lasting preference the user states (how to be called, how long \
                      the answers should be, what to avoid), so that later conversations know \
                      it. Call it once per preference, whenever the user tells you to \
                      remember something about them; never for a one-off request."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    // Third person: read back later, « je » was taken by
                    // the model for itself (JAR-501).
                    "description": "The preference, in the user's language and about them in \
                                    the third person (\"L'utilisateur veut être appelé \
                                    Alex\"), at most 300 characters.",
                },
            },
            "required": ["text"],
            "additionalProperties": false,
        }),
    }
}

/// Whether `call` is the core's `memory.remember`.
pub(crate) fn is_remember(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == MEMORY_REMEMBER
}

/// Whether what `call` asks to remember can be kept.
///
/// # Errors
///
/// A reason the model can read: no text, an unknown field, or a text past
/// [`PREFERENCE_MAX_CHARS`] characters or [`MEMORY_ITEM_MAX_BYTES`] bytes.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if !is_remember(call) {
        return Ok(());
    }
    preference(&call.arguments).map(drop)
}

/// The preference `memory.remember` with `arguments` asks to keep, its
/// spaces collapsed as the requests kept at a close are.
///
/// # Errors
///
/// As [`check`].
pub(crate) fn preference(arguments: &Value) -> Result<String, String> {
    let RememberArgs { text } = RememberArgs::deserialize(arguments)
        .map_err(|err| format!("memory.remember takes a text: {err}"))?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err("memory.remember needs a preference to remember".to_owned());
    }
    let characters = text.chars().count();
    if characters > PREFERENCE_MAX_CHARS {
        return Err(format!(
            "memory.remember takes at most {PREFERENCE_MAX_CHARS} characters; \
             this preference has {characters}"
        ));
    }
    if text.len() > MEMORY_ITEM_MAX_BYTES {
        return Err(format!(
            "memory.remember takes at most {MEMORY_ITEM_MAX_BYTES} bytes of UTF-8; \
             this preference has {}",
            text.len()
        ));
    }
    Ok(text)
}

/// Answers `memory.remember`: the orchestrator.
#[async_trait]
pub(crate) trait MemoryControl: Send + Sync {
    /// Keeps `text` as a preference; says what the model may tell, or why
    /// not.
    async fn remember(self: Arc<Self>, text: String) -> Result<String, String>;
}

/// Gives the agent loop what answers its `memory.remember`, made after it
/// (the orchestrator drives the loop). Weak, so neither keeps the other
/// alive.
#[derive(Clone, Default)]
pub struct MemoryLink(Arc<OnceLock<Weak<dyn MemoryControl>>>);

impl std::fmt::Debug for MemoryLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryLink")
            .field("bound", &self.is_bound())
            .finish()
    }
}

impl MemoryLink {
    /// Binds the link, once: a second binding is ignored.
    pub(crate) fn bind(&self, control: Weak<dyn MemoryControl>) {
        if self.0.set(control).is_err() {
            tracing::warn!("memory.remember is already answered");
        }
    }

    /// Whether something answers the tool.
    pub(crate) fn is_bound(&self) -> bool {
        self.0.get().is_some()
    }
}

/// Runs an allowed `memory.remember` through `link`.
///
/// The write runs in a task of its own: a turn cancelled meanwhile stops
/// waiting for it, never leaves the user's preference half told.
///
/// # Errors
///
/// A reason the model can read: the preference cannot be kept, or nothing
/// answers the tool.
pub(crate) async fn run(link: &MemoryLink, call: &ToolCall) -> Result<String, String> {
    let text = preference(&call.arguments)?;
    let control = link
        .0
        .get()
        .and_then(Weak::upgrade)
        .ok_or("the memory cannot be reached")?;
    tokio::spawn(control.remember(text).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "remembering a preference stopped");
            "the preference could not be remembered".to_owned()
        })?
}

#[cfg(test)]
mod tests;
