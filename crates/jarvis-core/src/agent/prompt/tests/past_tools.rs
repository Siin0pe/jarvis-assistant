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
fn an_online_accounts_result_keeps_its_ids_and_a_plugins_none() {
    const LISTED: &str = r#"{"threads":[{"id":"1a2b","subject":"Facture"}]}"#;
    let read_again = |plugin: &str| {
        let id = ToolCallId::new("t1.1");
        let turn = Turn {
            tool_calls: vec![ToolCall {
                id: id.clone(),
                plugin_id: PluginId::new(plugin),
                tool: "search_threads".to_owned(),
                arguments: json!({}),
                decision: None,
                summary: None,
                label: None,
            }],
            tool_results: vec![ToolResult {
                call_id: id,
                content: vec![text_part(LISTED)],
                outcome: ToolOutcome::Done,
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
            .into_iter()
            .find_map(|message| match message {
                ChatMessage::Tool { text, .. } => Some(text),
                _ => None,
            })
            .unwrap()
    };
    let online = read_again(&format!("{}1", jarvis_protocol::CONNECTION_OWNER_PREFIX));
    assert!(online.contains("1a2b"), "{online}");
    assert!(!online.contains("Facture"), "{online}");
    assert_eq!(read_again("jarvis.mail"), RAN);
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
