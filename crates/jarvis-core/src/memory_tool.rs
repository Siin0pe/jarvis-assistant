//! The core tool `memory.remember` (EF-29): the model keeps a
//! lasting preference the user states during a turn (« je préfère les
//! réponses courtes », « appelle-moi Alex ») or a procedure the user teaches
//! for a recurring task (« quand je te demande une fiche… »), so that later
//! conversations follow it. The agent loop offers and runs it, the permission
//! gate refuses what it cannot read, refuses procedures after text from
//! outside, asks a card for every procedure and for preferences after text
//! from outside (ADR-0030), and the orchestrator stores it and says what it
//! kept.
//!
//! The model writes either a preference (`text` alone, kept with
//! [`MemoryKind::Preference`](jarvis_protocol::MemoryKind::Preference)) or a
//! procedure (`task` and `text`, kept with
//! [`MemoryKind::Procedure`](jarvis_protocol::MemoryKind::Procedure)) through
//! the existing [`MemoryStore`](jarvis_protocol::MemoryStore) port.

use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{
    CORE_PLUGIN, CoreToolName, Lang, MEMORY_ITEM_MAX_BYTES, MemoryKind, ToolCall, ToolSpec,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::Instrument;

use crate::memory::{
    PREFERENCE_MAX_CHARS, TASK_MAX_CHARS, TaskRefusal, TextRefusal, memory_task, memory_text,
    procedure_fits,
};
use crate::messages;

/// Name of the core tool that remembers a preference or a procedure.
pub(crate) const MEMORY_REMEMBER: &str = CoreToolName::MemoryRemember.as_str();

/// The arguments of `memory.remember`, parsed strictly: the model's output
/// is untrusted (ADR-0007). Flat, with `text` required and `task` optional,
/// as [`spec`] declares it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RememberArgs {
    /// The preference (about the user in the third person), or the full steps
    /// of a procedure when `task` is set.
    text: String,
    /// The short name of the task a procedure answers; omitted for a preference.
    #[serde(default)]
    task: Option<String>,
}

/// What `memory.remember` asks to keep, already checked and collapsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Remembered {
    /// A lasting preference about the user.
    Preference(String),
    /// Steps the user taught for a named task.
    Procedure {
        /// Short name of the task.
        task: String,
        /// Full steps to follow for that task.
        steps: String,
    },
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: MEMORY_REMEMBER.to_owned(),
        description: "Keep a lasting preference or task procedure. Call it when asked to \
                      remember, never for a one-off request."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    // Third person for a preference: read back later, « je » was taken by
                    // the model for itself (JAR-501).
                    "description": "Preference (third person: \"L'utilisateur veut être appelé \
                                    Alex\") or full procedure steps, max 300 chars.",
                },
                "task": {
                    "type": "string",
                    "description": "Short task name for a procedure (\"fiche de révision\"); \
                                    omit for a preference.",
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

/// Whether `call` is the core's `memory.remember` with a `task` (a procedure).
/// Fails closed: any non-null `task` counts as a procedure.
pub(crate) fn is_procedure(call: &ToolCall) -> bool {
    is_remember(call) && !matches!(call.arguments.get("task"), None | Some(Value::Null))
}

/// Whether what `call` asks to remember can be kept.
///
/// # Errors
///
/// A reason the model can read: no text, an unknown field, a bad task name,
/// or a text past [`PREFERENCE_MAX_CHARS`] characters or
/// [`MEMORY_ITEM_MAX_BYTES`] bytes.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if !is_remember(call) {
        return Ok(());
    }
    remembered(&call.arguments).map(drop)
}

/// What `memory.remember` with `arguments` asks to keep, its spaces collapsed
/// as the requests kept at a close are.
///
/// # Errors
///
/// As [`check`].
pub(crate) fn remembered(arguments: &Value) -> Result<Remembered, String> {
    let RememberArgs { text, task } = RememberArgs::deserialize(arguments)
        .map_err(|err| format!("memory.remember takes a text: {err}"))?;
    match task {
        None => memory_text(MemoryKind::Preference, &text)
            .map(Remembered::Preference)
            .map_err(|refusal| match refusal {
                TextRefusal::Empty => "memory.remember needs a preference to remember".to_owned(),
                TextRefusal::TooManyCharacters(characters) => format!(
                    "memory.remember takes at most {PREFERENCE_MAX_CHARS} characters; \
                     this preference has {characters}"
                ),
                TextRefusal::TooManyBytes(bytes) => format!(
                    "memory.remember takes at most {MEMORY_ITEM_MAX_BYTES} bytes of UTF-8; \
                     this preference has {bytes}"
                ),
            }),
        Some(raw_task) => {
            let task = memory_task(&raw_task).map_err(|refusal| match refusal {
                TaskRefusal::Empty => {
                    "memory.remember task cannot be empty; omit task for a preference".to_owned()
                }
                TaskRefusal::NoWords => {
                    "memory.remember task must name the task in words".to_owned()
                }
                TaskRefusal::TooManyCharacters(characters) => format!(
                    "memory.remember task takes at most {TASK_MAX_CHARS} characters; \
                     this task has {characters}"
                ),
                TaskRefusal::TooManyBytes(bytes) => format!(
                    "memory.remember task takes at most {MEMORY_ITEM_MAX_BYTES} bytes of UTF-8; \
                     this task has {bytes}"
                ),
            })?;
            let steps =
                memory_text(MemoryKind::Procedure, &text).map_err(|refusal| match refusal {
                    TextRefusal::Empty => {
                        "memory.remember needs steps to remember for the task".to_owned()
                    }
                    TextRefusal::TooManyCharacters(characters) => format!(
                        "memory.remember takes at most {PREFERENCE_MAX_CHARS} characters; \
                         this procedure has {characters}"
                    ),
                    TextRefusal::TooManyBytes(bytes) => format!(
                        "memory.remember takes at most {MEMORY_ITEM_MAX_BYTES} bytes of UTF-8; \
                         this procedure has {bytes}"
                    ),
                })?;
            if procedure_fits(&task, &steps).is_err() {
                return Err(format!(
                    "memory.remember takes at most {MEMORY_ITEM_MAX_BYTES} bytes of UTF-8 for \
                     the task and its steps together; this procedure has {}",
                    task.len() + steps.len()
                ));
            }
            Ok(Remembered::Procedure { task, steps })
        }
    }
}

/// The receipt of a procedure `memory.remember`, in `lang`: `None` for a
/// preference (which keeps its template) or any other tool.
pub(crate) fn receipt(call: &ToolCall, done: bool, lang: Lang) -> Option<String> {
    if !is_remember(call) {
        return None;
    }
    let Ok(Remembered::Procedure { task, .. }) = remembered(&call.arguments) else {
        return None;
    };
    Some(if done {
        messages::procedure_remembered_receipt(lang, &task)
    } else {
        messages::remember_procedure_step(lang, &task)
    })
}

/// Answers `memory.remember`: the orchestrator.
#[async_trait]
pub(crate) trait MemoryControl: Send + Sync {
    /// Keeps `item` (preference or procedure); says what the model may tell,
    /// or why not.
    async fn remember(self: Arc<Self>, item: Remembered) -> Result<String, String>;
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
/// waiting for it, never leaves the user's memory half told.
///
/// # Errors
///
/// A reason the model can read: the item cannot be kept, or nothing answers
/// the tool.
pub(crate) async fn run(link: &MemoryLink, call: &ToolCall) -> Result<String, String> {
    let item = remembered(&call.arguments)?;
    let control = link
        .0
        .get()
        .and_then(Weak::upgrade)
        .ok_or("the memory cannot be reached")?;
    tokio::spawn(control.remember(item).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "remembering a memory item stopped");
            "the memory item could not be remembered".to_owned()
        })?
}

#[cfg(test)]
mod tests;
