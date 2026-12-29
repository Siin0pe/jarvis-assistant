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
    after_calls(&[(tool, arguments, outcome)])
}

/// The same for a turn of several calls, `t1.1`, `t1.2` and so on.
fn after_calls(calls: &[(&str, Value, ToolOutcome)]) -> Vec<ChatMessage> {
    let id = |index: usize| ToolCallId::new(format!("t1.{}", index + 1));
    let turn = Turn {
        input: UserInput::Text {
            text: REQUEST.to_owned(),
            attachments: None,
        },
        output: ANSWER.to_owned(),
        tool_calls: calls
            .iter()
            .enumerate()
            .map(|(index, (tool, arguments, _))| ToolCall {
                id: id(index),
                plugin_id: PluginId::new("jarvis.reminders"),
                tool: (*tool).to_owned(),
                arguments: arguments.clone(),
                decision: None,
                summary: None,
                label: None,
            })
            .collect(),
        tool_results: calls
            .iter()
            .enumerate()
            .map(|(index, (_, _, outcome))| ToolResult {
                call_id: id(index),
                content: vec![text_part("- r1: « appeler le garage », paul@example.com")],
                outcome: *outcome,
                undo: None,
                receipt: None,
                awaits: None,
                answer: None,
                names: None,
            })
            .collect(),
        ..context().turn
    };
    let mut messages = Vec::new();
    past_turn::push(&mut messages, &turn).unwrap();
    messages
}

#[test]
fn a_loaded_tool_is_given_again_after_the_step_that_loaded_it() {
    let messages = after_calls(&[
        (
            "tools.load",
            json!({ "tools": ["search_threads"] }),
            ToolOutcome::Done,
        ),
        ("search_threads", json!({}), ToolOutcome::Done),
        ("get_thread", json!({}), ToolOutcome::Done),
    ]);
    let steps: Vec<Vec<&str>> = messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Assistant { tool_calls, .. } if !tool_calls.is_empty() => {
                Some(tool_calls.iter().map(|call| call.name.as_str()).collect())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        steps,
        [vec!["tools.load"], vec!["search_threads", "get_thread"]]
    );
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
fn a_call_that_did_nothing_read_a_skill_or_is_too_long_is_left_out() {
    let long = json!({ "text": "a".repeat(MAX_ARGUMENTS) });
    for (tool, arguments, outcome) in [
        ("reminders.create", json!({}), ToolOutcome::Refused),
        ("reminders.create", json!({}), ToolOutcome::Failed),
        ("load_skill", json!({}), ToolOutcome::Done),
        ("study.write_sheet", long, ToolOutcome::Done),
    ] {
        assert_eq!(
            after(tool, arguments, outcome),
            [user(REQUEST), assistant(ANSWER)],
            "{tool} {outcome:?}"
        );
    }
}
