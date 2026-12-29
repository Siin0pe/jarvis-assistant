//! The tools of a past turn, as the conversation gives them to the model.

use jarvis_protocol::{PluginId, RequestedToolCall, ToolCall, ToolCallId, ToolOutcome, ToolResult};
use serde_json::{Value, json};

use super::super::past_turn::{MAX_ARGUMENTS, RAN};
use super::*;

const REQUEST: &str = "Rappelle-moi demain à 9 heures d'appeler le garage";
const ANSWER: &str = "Le rappel est bien programmé.";

/// A past turn whose one call, to `tool` with `arguments`, ended as `outcome`
/// and gave a text that holds an id and an address.
fn after(tool: &str, arguments: Value, outcome: ToolOutcome) -> Vec<ChatMessage> {
    let id = ToolCallId::new("t1.1");
    let turn = Turn {
        input: UserInput::Text {
            text: REQUEST.to_owned(),
            attachments: None,
        },
        output: ANSWER.to_owned(),
        tool_calls: vec![ToolCall {
            id: id.clone(),
            plugin_id: PluginId::new("jarvis.reminders"),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }],
        tool_results: vec![ToolResult {
            call_id: id,
            content: vec![text_part("- r1: « appeler le garage », paul@example.com")],
            outcome,
            undo: None,
            receipt: None,
            awaits: None,
            answer: None,
            names: None,
        }],
        ..context().turn
    };
    let mut messages = Vec::new();
    past_turn::push(&mut messages, &turn).unwrap();
    messages
}

#[test]
fn a_tool_that_ran_is_given_again_without_what_it_answered() {
    let arguments = json!({ "text": "appeler le garage" });
    assert_eq!(
        after("reminders.create", arguments.clone(), ToolOutcome::Done),
        [
            user(REQUEST),
            ChatMessage::Assistant {
                text: String::new(),
                tool_calls: vec![RequestedToolCall {
                    id: "t1.1".to_owned(),
                    name: "reminders.create".to_owned(),
                    arguments: arguments.to_string(),
                }],
            },
            ChatMessage::Tool {
                call_id: "t1.1".to_owned(),
                text: RAN.to_owned(),
            },
            assistant(ANSWER),
        ]
    );
}

#[test]
fn a_call_that_did_nothing_loaded_a_text_or_is_too_long_is_left_out() {
    let long = json!({ "text": "a".repeat(MAX_ARGUMENTS) });
    for (tool, arguments, outcome) in [
        ("reminders.create", json!({}), ToolOutcome::Refused),
        ("reminders.create", json!({}), ToolOutcome::Failed),
        ("load_skill", json!({}), ToolOutcome::Done),
        ("tools.load", json!({}), ToolOutcome::Done),
        ("study.write_sheet", long, ToolOutcome::Done),
    ] {
        assert_eq!(
            after(tool, arguments, outcome),
            [user(REQUEST), assistant(ANSWER)],
            "{tool} {outcome:?}"
        );
    }
}
