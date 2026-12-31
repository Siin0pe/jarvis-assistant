//! What the user said in the conversation, sent only to tools whose manifest
//! declares `hearsRequest` (ADR-0182, ADR-0191).

use jarvis_protocol::{ChatMessage, RequestedToolCall, SaidTurn, ToolCall, ToolContent};

use super::ports::PlanGate;
use super::prompt::{is_attached_paths, is_request};

/// What the user said, for the `calls` of an answer: nothing unless one
/// declares `hearsRequest`.
pub(super) fn for_calls(
    gate: &dyn PlanGate,
    calls: &[(String, ToolCall)],
    messages: &[ChatMessage],
) -> Vec<SaidTurn> {
    if calls
        .iter()
        .any(|(_, call)| gate.hears(&call.plugin_id, &call.tool))
    {
        turns(gate, messages)
    } else {
        Vec::new()
    }
}

/// The messages of the user, the newest first. The note that may follow their
/// words in one message (`prompt.rs`) is no word of theirs, nor are the names
/// of the files attached: « Recette 45 minutes.pdf » asks for no timer of 45
/// minutes.
fn turns(gate: &dyn PlanGate, messages: &[ChatMessage]) -> Vec<SaidTurn> {
    let mut turns: Vec<SaidTurn> = Vec::new();
    let mut done = false;
    for message in messages.iter().rev() {
        match message {
            ChatMessage::User(parts) if is_request(message) => {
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
                // The answers of the turn itself come after its request: they
                // belong to no earlier turn, and the call being run has not
                // succeeded yet.
                let Some(turn) = turns.last_mut() else {
                    continue;
                };
                let changes = |call: &RequestedToolCall| gate.changes_heard(&call.name);
                done |= tool_calls.iter().any(changes);
                if turn.before.is_empty() && !text.trim().is_empty() {
                    turn.before.clone_from(text);
                }
                if text.contains('?') {
                    turn.questions.push(text.clone());
                }
            }
            ChatMessage::User(_)
            | ChatMessage::Tool { .. }
            | ChatMessage::System(_)
            | ChatMessage::Context(_) => {}
        }
    }
    turns
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use jarvis_protocol::{
        AttachedFiles, ChatMessage, PluginId, RequestedToolCall, SaidTurn, ToolCall, ToolCallId,
        ToolContent, TurnId, UserInput,
    };
    use serde_json::json;
    use tokio_util::sync::CancellationToken;

    use super::{for_calls, turns};
    use crate::agent::ports::{PlanFacts, PlanGate, Reviewed};
    use crate::agent::prompt::{request_parts, tool_images};

    struct Gate {
        hears: &'static [&'static str],
        changes: &'static [&'static str],
    }

    #[async_trait]
    impl PlanGate for Gate {
        async fn review(
            &self,
            _turn_id: &TurnId,
            _calls: Vec<ToolCall>,
            _facts: &PlanFacts<'_>,
            _cancel: &CancellationToken,
        ) -> Vec<Reviewed> {
            Vec::new()
        }

        fn hears(&self, _plugin: &PluginId, tool: &str) -> bool {
            self.hears.contains(&tool)
        }

        fn changes_heard(&self, tool: &str) -> bool {
            self.changes.contains(&tool)
        }
    }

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
        let gate = Gate {
            hears: &["tool.create", "tool.list"],
            changes: &["tool.create"],
        };
        let messages = [
            user("Rappelle-moi demain"),
            // A read that hears, or a change that does not hear, does not mark
            // a past request handled.
            jarvis("De quoi ?", Some("tool.list")),
            jarvis("", Some("other.write")),
            user("D'appeler Alex"),
            jarvis("", Some("tool.create")),
            jarvis("C'est noté.", None),
            user("Rajoute cinq minutes"),
            // The turn's own answer and pending call do not mark it done.
            jarvis("Lequel ?", Some("tool.create")),
        ];
        let said = |said: &str, before: &str, questions: &[&str], done| SaidTurn {
            said: said.to_owned(),
            before: before.to_owned(),
            questions: questions.iter().map(|&text| text.to_owned()).collect(),
            done,
        };
        assert_eq!(
            turns(&gate, &messages),
            [
                said("Rajoute cinq minutes", "C'est noté.", &[], false),
                said("D'appeler Alex", "De quoi ?", &["De quoi ?"], true),
                said("Rappelle-moi demain", "", &[], false),
            ]
        );
    }

    #[test]
    fn the_images_a_tool_returned_were_not_said() {
        let gate = Gate {
            hears: &[],
            changes: &[],
        };
        let image = ToolContent::Image {
            mime_type: "image/png".to_owned(),
            data: "PIXELS".to_owned(),
        };
        let messages = [
            user("Rappelle-moi demain ce qu'il y a sur cette affiche"),
            jarvis("", Some("files.read")),
            tool_images(vec![image]).unwrap(),
        ];
        let heard = turns(&gate, &messages);
        assert_eq!(heard.len(), 1);
        assert_eq!(
            heard[0].said,
            "Rappelle-moi demain ce qu'il y a sur cette affiche"
        );
    }

    #[test]
    fn the_name_of_an_attached_file_was_not_said() {
        let gate = Gate {
            hears: &[],
            changes: &[],
        };
        let input = UserInput::Text {
            text: "Résume ce fichier et mets un minuteur".to_owned(),
            attachments: AttachedFiles::try_from(vec![
                "/home/me/Recette 45 minutes.pdf".to_owned(),
            ])
            .ok(),
        };
        let messages = [ChatMessage::User(request_parts(&input).unwrap())];
        assert_eq!(
            turns(&gate, &messages)[0].said,
            "Résume ce fichier et mets un minuteur"
        );
    }

    #[test]
    fn for_calls_sends_words_only_when_a_call_hears_the_request() {
        let gate = Gate {
            hears: &["tool.create"],
            changes: &["tool.create"],
        };
        let call = |tool: &str| {
            (
                "m0".to_owned(),
                ToolCall {
                    id: ToolCallId::new("c1"),
                    plugin_id: PluginId::new("jarvis.any"),
                    tool: tool.to_owned(),
                    arguments: json!({}),
                    decision: None,
                    summary: None,
                    label: None,
                },
            )
        };
        let messages = [user("Mets cinq minutes")];
        assert_eq!(
            for_calls(&gate, &[call("other.write")], &messages),
            Vec::new()
        );
        let heard = for_calls(&gate, &[call("tool.create")], &messages);
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].said, "Mets cinq minutes");
    }
}
