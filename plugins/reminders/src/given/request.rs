//! What the user's request says, with the questions of Jarvis it answers.

use jarvis_protocol::SaidTurn;

mod en;
mod fr;

/// The texts of the request, the newest first: the last message of the user,
/// and a question of Jarvis just before it with what it answers: « Demain à 9
/// heures ? », « Oui ». The question may stand anywhere in what Jarvis said
/// since: a sentence or a notice may follow it. An older request is left out:
/// its words are its own.
pub(super) fn parts(turns: &[SaidTurn]) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    for turn in turns {
        parts.push(Part::Said(&turn.said));
        if turn.questions.is_empty() {
            break;
        }
        parts.extend(turn.questions.iter().map(|text| Part::Asked(text)));
    }
    parts
}

/// Whether `question` asks which timer the user means.
pub(super) fn asks_which(question: &str) -> bool {
    let question = question.to_lowercase();
    fr::ASKS_WHICH
        .iter()
        .chain(en::ASKS_WHICH)
        .any(|asked| question.contains(asked))
}

/// A text of the request.
#[derive(Debug, Clone, Copy)]
pub(super) enum Part<'a> {
    /// By the user.
    Said(&'a str),
    /// By Jarvis, as a question.
    Asked(&'a str),
}

/// Whether a text of the request holds what is looked for, `said` by the user
/// or `asked` by Jarvis.
pub(super) fn says(
    turns: &[SaidTurn],
    said: impl Fn(&str) -> bool,
    asked: impl Fn(&str) -> bool,
) -> bool {
    parts(turns).into_iter().any(|part| match part {
        Part::Said(text) => said(text),
        Part::Asked(text) => asked(text),
    })
}
