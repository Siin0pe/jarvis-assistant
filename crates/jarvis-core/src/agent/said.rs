//! What the user said in the conversation, sent to the reminders alone: they
//! check a day, a time or a length the model wrote against it (ADR-0182).

use jarvis_protocol::{ChatMessage, RequestedToolCall, SaidTurn, ToolCall, ToolContent};

use super::prompt::is_attached_paths;

/// The plugin that receives the user's words, and no other one, nor a
/// connection.
pub(super) const REMINDERS_PLUGIN: &str = "jarvis.reminders";

/// The tools that end a request once one ran for it. The conversation gives
/// the calls that did what they asked (`prompt/past_turn.rs`): a sentence of
/// Jarvis that claims it proves nothing.
const CHANGING: &[&str] = &[
    "reminders.create",
    "reminders.update",
    "reminders.snooze",
    "reminders.cancel",
    "reminders.done",
];

/// What the user said, for the `calls` of an answer: nothing unless one goes to
/// the reminders.
pub(super) fn for_calls(calls: &[(String, ToolCall)], messages: &[ChatMessage]) -> Vec<SaidTurn> {
    let reminders = |call: &ToolCall| call.plugin_id.as_str() == REMINDERS_PLUGIN;
    if calls.iter().any(|(_, call)| reminders(call)) {
        turns(messages)
    } else {
        Vec::new()
    }
}

/// The messages of the user, the newest first. The note that may follow their
/// words in one message (`prompt.rs`) is no word of theirs, nor are the names
/// of the files attached: « Recette 45 minutes.pdf » asks for no timer of 45
/// minutes.
fn turns(messages: &[ChatMessage]) -> Vec<SaidTurn> {
    let mut turns: Vec<SaidTurn> = Vec::new();
    let mut done = false;
    for message in messages.iter().rev() {
        match message {
            ChatMessage::User(parts) => {
                let said = parts.iter().find_map(|part| match part {
                    ToolContent::Text { text } if !is_attached_paths(text) => Some(text),
                    _ => None,
                });
                turns.push(SaidTurn {
                    said: said.cloned().unwrap_or_default(),
                    done: std::mem::take(&mut done),
                    ..SaidTurn::default()
                });
            }
            ChatMessage::Assistant { text, tool_calls } => {
                let changes = |call: &RequestedToolCall| CHANGING.contains(&call.name.as_str());
                done |= tool_calls.iter().any(changes);
                // The answers of the turn itself come after its request.
                let Some(turn) = turns.last_mut() else {
                    continue;
                };
                if turn.before.is_empty() && !text.trim().is_empty() {
                    turn.before.clone_from(text);
                }
                if text.contains('?') {
                    turn.questions.push(text.clone());
                }
            }
            ChatMessage::Tool { .. } | ChatMessage::System(_) | ChatMessage::Context(_) => {}
        }
    }
    turns
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{
        AttachedFiles, ChatMessage, Lang, RequestedToolCall, SaidTurn, ToolContent, UserInput,
    };

    use super::turns;
    use crate::agent::prompt::request_parts;

    fn user(text: &str) -> ChatMessage {
        ChatMessage::User(vec![ToolContent::Text {
            text: text.to_owned(),
        }])
    }

    fn jarvis(text: &str, tool: Option<&str>) -> ChatMessage {
        ChatMessage::Assistant {
            text: text.to_owned(),
            tool_calls: tool
                .map(|name| RequestedToolCall {
                    id: "p1".to_owned(),
                    name: name.to_owned(),
                    arguments: "{}".to_owned(),
                })
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn each_message_of_the_user_comes_with_what_jarvis_said_around_it() {
        let messages = [
            user("Rappelle-moi demain"),
            jarvis("De quoi ?", None),
            user("D'appeler Alex"),
            jarvis("", Some("reminders.create")),
            jarvis("C'est noté.", None),
            user("Rajoute cinq minutes"),
            // The turn's own answer is no part of what the request answers.
            jarvis("Lequel ?", Some("reminders.list")),
        ];
        let said = |said: &str, before: &str, questions: &[&str], done| SaidTurn {
            said: said.to_owned(),
            before: before.to_owned(),
            questions: questions.iter().map(|&text| text.to_owned()).collect(),
            done,
        };
        assert_eq!(
            turns(&messages),
            [
                said("Rajoute cinq minutes", "C'est noté.", &[], false),
                said("D'appeler Alex", "De quoi ?", &["De quoi ?"], true),
                said("Rappelle-moi demain", "", &[], false),
            ]
        );
    }

    #[test]
    fn the_name_of_an_attached_file_was_not_said() {
        let input = UserInput::Text {
            text: "Résume ce fichier et mets un minuteur".to_owned(),
            attachments: AttachedFiles::try_from(vec![
                "/home/me/Recette 45 minutes.pdf".to_owned(),
            ])
            .ok(),
        };
        let messages = [ChatMessage::User(request_parts(&input, Lang::Fr).unwrap())];
        assert_eq!(
            turns(&messages)[0].said,
            "Résume ce fichier et mets un minuteur"
        );
    }
}
