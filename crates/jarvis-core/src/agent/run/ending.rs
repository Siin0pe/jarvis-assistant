//! How a turn ends besides its answer: an answer cut by its length limit, a
//! request too long for the model's context, and a turn that `listen.pause`
//! or `turn.stop` ends.

use jarvis_protocol::{EngineEvent, Lang, ToolCallId, TurnContext};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::attached::file_name;
use super::stop::{Stop, emit};
use crate::messages;
use crate::quiet_tool::{self, Quiet};

/// Says the model's answer was cut by its length limit, in the
/// turn's language: the text received stays, and none of the cut answer's
/// tool calls runs.
pub(super) async fn say_cut(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    // The line break ends the cut sentence before the notice in the
    // splitter, so the two are spoken apart.
    let text = format!("\n{}", messages::answer_cut_too_long(lang));
    emit(events, cancel, EngineEvent::TextDelta(text)).await
}

/// Says the request does not fit the model's context, in the turn's
/// language: the turn then fails, nothing sent past the context.
pub(super) async fn say_too_long(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = format!("\n{}", messages::request_too_long(lang));
    emit(events, cancel, EngineEvent::TextDelta(text)).await
}

/// Says no action was carried out, in the turn's language: the model
/// claimed an action twice without calling a tool (JAR-425).
pub(super) async fn say_not_done(
    lang: Lang,
    after_text: bool,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = messages::not_done_yet(lang);
    let delta = if after_text {
        format!("\n{text}")
    } else {
        text
    };
    emit(events, cancel, EngineEvent::TextDelta(delta)).await
}

/// Says the user's answer was not taken (`pending.rs`): `reminder`, on its
/// own line when the answer said something.
pub(super) async fn say_reminder(
    reminder: String,
    after_text: bool,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let delta = if after_text {
        format!("\n{reminder}")
    } else {
        reminder
    };
    emit(events, cancel, EngineEvent::TextDelta(delta)).await
}

/// Says the step the user refused is left undone, in the turn's language.
pub(super) async fn say_refused(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = messages::declined(lang);
    emit(events, cancel, EngineEvent::TextDelta(text)).await
}

/// Why the model does not see an attached image, as far as the core knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unseen {
    /// The model in use has no vision projector.
    BlindModel,
    /// No running tool opens it.
    NoTool,
}

/// Says that the images at `paths` cannot be seen, and why, in the turn's
/// language. Jarvis says it, before the model answers: left to itself, the
/// model described something else.
pub(super) async fn say_unseen(
    lang: Lang,
    why: Unseen,
    paths: &[&str],
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    // A name came with its file: on one line, whatever it holds.
    let names: String = paths
        .iter()
        .map(|path| file_name(path))
        .collect::<Vec<_>>()
        .join(", ")
        .replace(char::is_control, " ");
    let text = match why {
        Unseen::BlindModel => messages::images_unseen(lang, &names),
        Unseen::NoTool => messages::images_not_opened(lang, &names),
    };
    emit(events, cancel, EngineEvent::TextDelta(text + "\n")).await
}

/// Says that the long file `call_id` opened is being read whole, in the turn's
/// language: it takes a minute. The orchestrator says it once a turn, and
/// not after other words of the turn (ADR-0108); the step shows its progress.
pub(super) async fn say_reading_whole(
    lang: Lang,
    call_id: ToolCallId,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let slow = EngineEvent::ToolSlow {
        call_id,
        text: messages::long_file_reading(lang),
    };
    emit(events, cancel, slow).await
}

/// Says that only the beginning of the file `name` is read, in the
/// turn's language. Jarvis says it: told by a note alone, the model answers as
/// if it had read the whole file.
pub(super) async fn say_partly_read(
    lang: Lang,
    name: &str,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    // A name came with its file: on one line, whatever it holds.
    let name = name.replace(char::is_control, " ");
    let text = messages::long_file_partly_read(lang, &name);
    emit(events, cancel, EngineEvent::TextDelta(text + "\n")).await
}

/// Says that only `given` of the `asked` lines of the file `name` are read, in
/// the turn's language: told by a note alone, the model gave twelve lines as
/// the fifty asked for.
pub(super) async fn say_lines_cut(
    lang: Lang,
    name: &str,
    given: usize,
    asked: usize,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    // A name came with its file: on one line, whatever it holds.
    let name = name.replace(char::is_control, " ");
    let count = |lines: usize| i64::try_from(lines).unwrap_or(i64::MAX);
    let text = messages::long_file_lines_cut(lang, &name, count(given), count(asked));
    emit(events, cancel, EngineEvent::TextDelta(text + "\n")).await
}

/// Ends the turn after an answer cut by its length limit: on the plugins'
/// `words` when some wait, as the cut text was not said.
pub(super) async fn after_cut(
    words: Option<String>,
    said: bool,
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    match words {
        Some(words) => say_words(words, said, cancel, events).await,
        None => say_cut(lang, cancel, events).await,
    }
}

/// Ends the turn on the plugins' `words`, unless they were already `said`
/// (ADR-0166).
pub(super) async fn say_words(
    words: String,
    said: bool,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    if said {
        return Ok(());
    }
    emit(events, cancel, EngineEvent::TextDelta(words)).await
}

/// Ends a turn after `listen.pause` or `turn.stop`, without asking the
/// model again. A pause ends with the direct command's phrase, in the
/// turn's language, unless the step that called it said something
/// (`said`): the user hears the same words as for « pause ». A stop ends the turn interrupted,
/// as « stop » does: nothing more is said.
pub(super) async fn end_quietly(
    quiet: Quiet,
    context: &TurnContext,
    said: bool,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    match quiet {
        Quiet::Stop => Err(Stop::Interrupted),
        Quiet::Pause if said => Ok(()),
        Quiet::Pause => {
            let text = quiet_tool::paused_text(context.turn.lang);
            emit(events, cancel, EngineEvent::TextDelta(text)).await
        }
    }
}
