//! The tools of a past turn, as the conversation gives them to the model.

use jarvis_protocol::{PluginId, RequestedToolCall, ToolCall, ToolCallId, ToolOutcome, ToolResult};
use serde_json::{Value, json};

use super::super::past_turn::{MAX_ARGUMENTS, RAN, READ};
use super::{
    Arc, BTreeMap, ChatMessage, HashMap, ReplayedNames, Turn, UserInput, assistant, context,
    past_turn, text_part, user,
};

const REQUEST: &str = "Rappelle-moi demain à 9 heures d'appeler le garage";
const ANSWER: &str = "Le rappel est bien programmé.";

/// A past turn whose one call, to `tool` with `arguments`, ended as `outcome`
/// and gave a text that holds an id and an address. Only a reminder created
/// has a receipt, as the gate gives one to a change alone.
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
                receipt: (calls[index].0 == "reminders.create").then(|| "Rappel créé".to_owned()),
                recorded: None,
                names: None,
            })
            .collect(),
        ..context().turn
    };
    let mut messages = Vec::new();
    let mut replayed = ReplayedNames::default();
    past_turn::push(&mut messages, &turn, &HashMap::new(), &mut replayed).unwrap();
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
                recorded: None,
                names: None,
            }],
            ..context().turn
        };
        let mut messages = Vec::new();
        let mut replayed = ReplayedNames::default();
        past_turn::push(&mut messages, &turn, &HashMap::new(), &mut replayed).unwrap();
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
    assert_eq!(read_again("jarvis.mail"), READ);
}

#[test]
fn a_builtin_plugins_remembered_names_replay_compactly_and_keep_the_latest() {
    let plugin = PluginId::new("jarvis.reminders");
    let first_id = ToolCallId::new("t1.1");
    let second_id = ToolCallId::new("t1.2");
    let turn = Turn {
        tool_calls: vec![
            ToolCall {
                id: first_id.clone(),
                plugin_id: plugin.clone(),
                tool: "reminders.list".to_owned(),
                arguments: json!({}),
                decision: None,
                summary: None,
                label: None,
            },
            ToolCall {
                id: second_id.clone(),
                plugin_id: plugin.clone(),
                tool: "reminders.update".to_owned(),
                arguments: json!({ "id": "r1", "text": "Nouveau" }),
                decision: None,
                summary: None,
                label: None,
            },
        ],
        tool_results: vec![
            ToolResult {
                call_id: first_id.clone(),
                content: vec![text_part("- r1: « Ancien » (tomorrow 09:00)")],
                outcome: ToolOutcome::Done,
                undo: None,
                receipt: None,
                recorded: None,
                names: None,
            },
            ToolResult {
                call_id: second_id.clone(),
                content: vec![text_part("Updated.")],
                outcome: ToolOutcome::Done,
                undo: None,
                receipt: None,
                recorded: None,
                names: None,
            },
        ],
        ..context().turn
    };
    let call_names = HashMap::from([
        (
            first_id,
            Arc::new(BTreeMap::from([("r1".to_owned(), "Ancien".to_owned())])),
        ),
        (
            second_id,
            Arc::new(BTreeMap::from([("r1".to_owned(), "Nouveau".to_owned())])),
        ),
    ]);
    let mut messages = Vec::new();
    let mut replayed = ReplayedNames::default();
    past_turn::push(&mut messages, &turn, &call_names, &mut replayed).unwrap();

    let tool_texts: Vec<&str> = messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(tool_texts.len(), 2);
    // Only `{id: name}` is replayed, never the dated result text.
    assert!(
        tool_texts[0].contains(r#"{"r1":"Ancien"}"#),
        "{tool_texts:?}"
    );
    assert!(!tool_texts[0].contains("tomorrow 09:00"), "{tool_texts:?}");
    assert!(
        tool_texts[1].contains(r#"{"r1":"Nouveau"}"#),
        "{tool_texts:?}"
    );
    // Latest replayed name wins without erasing to `None`.
    assert_eq!(replayed.get(&plugin, "r1"), Some("Nouveau"));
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
fn a_call_that_only_read_says_its_result_is_not_kept() {
    let answers: Vec<String> = after_calls(&[
        (
            "tools.load",
            json!({ "tools": ["files.read"] }),
            ToolOutcome::Done,
        ),
        ("files.read", json!({}), ToolOutcome::Done),
        ("reminders.create", json!({}), ToolOutcome::Done),
    ])
    .into_iter()
    .filter_map(|message| match message {
        ChatMessage::Tool { text, .. } => Some(text),
        _ => None,
    })
    .collect();
    assert_eq!(answers, [RAN, READ, RAN]);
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
