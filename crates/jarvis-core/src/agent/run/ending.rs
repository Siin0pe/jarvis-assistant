//! How a turn ends besides its answer: an answer cut by its length limit, a
//! request too long for the model's context, and a turn that `listen.pause`
//! or `turn.stop` ends.

use jarvis_protocol::{EngineEvent, Lang, TurnContext};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::attached::file_name;
use super::stop::{Stop, emit};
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
    let text = match lang {
        Lang::Fr => "\nJe m'arrête là, c'était trop long. Demande-moi la suite si tu veux.",
        Lang::En => "\nI'll stop there, it was too long. Ask me for the rest if you want.",
    };
    emit(events, cancel, EngineEvent::TextDelta(text.to_owned())).await
}

/// Says the request does not fit the model's context, in the turn's
/// language: the turn then fails, nothing sent past the context.
pub(super) async fn say_too_long(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = match lang {
        Lang::Fr => "\nC'est trop long pour moi. Raccourcis ta demande.",
        Lang::En => "\nThat is too long for me. Make your request shorter.",
    };
    emit(events, cancel, EngineEvent::TextDelta(text.to_owned())).await
}

/// Says no action was carried out, in the turn's language: the model
/// claimed an action twice without calling a tool (JAR-425).
pub(super) async fn say_not_done(
    lang: Lang,
    after_text: bool,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = match lang {
        Lang::Fr => "Je ne l'ai pas encore fait.",
        Lang::En => "I haven't done it yet.",
    };
    let delta = if after_text {
        format!("\n{text}")
    } else {
        text.to_owned()
    };
    emit(events, cancel, EngineEvent::TextDelta(delta)).await
}

/// Says a figure that changes could not be checked, in the turn's language:
/// the model gave one from memory (JAR-507).
pub(super) async fn say_not_checked(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = match lang {
        Lang::Fr => "Je n'ai pas pu vérifier, alors je préfère ne pas te donner de chiffre.",
        Lang::En => "I couldn't check, so I'd rather not give you a figure.",
    };
    emit(events, cancel, EngineEvent::TextDelta(text.to_owned())).await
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
    let text = match lang {
        Lang::Fr => "D'accord, je ne le fais pas.",
        Lang::En => "Okay, I won't do it.",
    };
    emit(events, cancel, EngineEvent::TextDelta(text.to_owned())).await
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
    let text = match (lang, why) {
        (Lang::Fr, Unseen::BlindModel) => {
            format!("Je ne peux pas voir {names} : le modèle choisi ne lit pas les images.\n")
        }
        (Lang::Fr, Unseen::NoTool) => format!(
            "Je n'ai pas pu ouvrir {names} : vérifie dans Fonctions que la lecture des fichiers \
             est activée.\n"
        ),
        (Lang::En, Unseen::BlindModel) => {
            format!("I can't see {names}: the chosen model does not read images.\n")
        }
        (Lang::En, Unseen::NoTool) => format!(
            "I couldn't open {names}: check in Functions that reading files is turned on.\n"
        ),
    };
    emit(events, cancel, EngineEvent::TextDelta(text)).await
}

/// Says that a long file is being read whole, in the turn's language: it takes
/// a minute, and the user would wait without knowing.
pub(super) async fn say_reading_whole(
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let text = match lang {
        Lang::Fr => "C'est un long fichier, je le lis en entier.",
        Lang::En => "It's a long file, I'm reading all of it.",
    };
    emit(events, cancel, EngineEvent::ToolSlow(text.to_owned())).await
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
    // A name came with its file: on one line, whatever it holds. The line
    // before ends what the model may have said in this turn.
    let name = name.replace(char::is_control, " ");
    let text = match lang {
        Lang::Fr => format!(
            "\n{name} est trop long pour que je le lise en entier : je n'en lis que le début.\n"
        ),
        Lang::En => {
            format!("\n{name} is too long for me to read whole: I'm only reading its beginning.\n")
        }
    };
    emit(events, cancel, EngineEvent::TextDelta(text)).await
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
            let text = quiet_tool::paused_text(context.turn.lang).to_owned();
            emit(events, cancel, EngineEvent::TextDelta(text)).await
        }
    }
}
