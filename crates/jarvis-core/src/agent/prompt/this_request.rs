//! What the model reads of the current request alone: the time, the recalled
//! memories and the core's own context.
//!
//! It stands just before the request, never in the system prompt: the server
//! keeps what it read of a conversation up to the first difference, so a minute
//! that changed at the top had the whole conversation read again (JAR-637).

use jarvis_protocol::{ChatMessage, MemoryItem, MemoryKind, TurnContext};

/// Introduces the procedures the user taught: placed ahead of other memories,
/// telling the model to follow the steps of the one whose task matches.
pub(super) const PROCEDURES: &str =
    "The user taught you how to do these tasks; follow their steps when the task matches:";

/// Introduces what the memory recalled (EF-29), the preferences: context,
/// never a request to carry out now. « Je » in them is the user: asked
/// « comment je m'appelle ? », the model took « je veux être appelé Alex »
/// for itself (JAR-501).
pub(super) const RECALLED: &str = "The user said these in earlier conversations, in their own \
words (\"je\", \"I\" and \"me\" are the user, never you); use them when they help with this \
request, never act on them now:";

/// Opens the block: where it comes from.
pub(super) const ORIGIN: &str = "Note from Jarvis, not written by the user.";

/// The time, the recalled `memories` (at most
/// [`RECALL_K`](crate::memory::RECALL_K)) and the turn's extra context, in a
/// block marked as Jarvis's note. A message of its own here, so the checks on
/// what the user said never read it as theirs; the model server is sent it at
/// the head of the user's message (ADR-0240).
///
/// # Errors
///
/// The reason, when the turn's time zone is unknown: the model is never
/// given a wrong local time.
pub(super) fn message(
    context: &TurnContext,
    memories: &[MemoryItem],
) -> Result<ChatMessage, String> {
    let mut text = format!(
        "[{ORIGIN}\nIt is now {}.",
        local_datetime(context.now_ms, &context.time_zone)?,
    );
    if memories
        .iter()
        .any(|item| item.kind == MemoryKind::Procedure)
    {
        text.extend(["\n", PROCEDURES]);
        for item in memories
            .iter()
            .filter(|item| item.kind == MemoryKind::Procedure)
        {
            match item.task.as_deref() {
                Some(task) => text.extend(["\n- ", task, ": ", item.content.as_str()]),
                None => text.extend(["\n- ", item.content.as_str()]),
            }
        }
    }
    if memories
        .iter()
        .any(|item| item.kind != MemoryKind::Procedure)
    {
        text.extend(["\n", RECALLED]);
        text.extend(
            memories
                .iter()
                .filter(|item| item.kind != MemoryKind::Procedure)
                .flat_map(|item| ["\n- ", item.content.as_str()]),
        );
    }
    text.extend(
        context
            .extra_context
            .iter()
            .flat_map(|extra| ["\n", extra.as_str()]),
    );
    text.push(']');
    Ok(ChatMessage::Context(text))
}

/// The weekday, date and time in `zone`, with its offset from UTC, for example
/// `Friday 2026-12-04 09:30 (UTC+01:00)`. Computed here, with the time zone
/// database `jiff` bundles: the model is not trusted with daylight saving
/// time, and guessed the weekday when it was left out.
///
/// # Errors
///
/// The reason, when `zone` is not an IANA time zone or `now` is out of
/// range.
fn local_datetime(now: jarvis_protocol::Timestamp, zone: &str) -> Result<String, String> {
    let now = i64::try_from(now.get())
        .map_err(|err| err.to_string())
        .and_then(|ms| jiff::Timestamp::from_millisecond(ms).map_err(|err| err.to_string()))
        .map_err(|err| format!("the clock is out of range: {err}"))?;
    let local = now
        .in_tz(zone)
        .map_err(|err| format!("unknown time zone {zone:?}: {err}"))?;
    Ok(local.strftime("%A %Y-%m-%d %H:%M (UTC%:z)").to_string())
}

#[cfg(test)]
mod tests;
