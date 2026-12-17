use jarvis_protocol::{PluginId, ToolCallId};
use serde_json::json;

use super::*;

fn cancel(id: &Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("t1.2"),
        plugin_id: PluginId::new("jarvis.reminders"),
        tool: "reminders.cancel".to_owned(),
        arguments: json!({ "id": id.clone() }),
        decision: None,
        summary: None,
        label: None,
    }
}

fn listed(text: &str) -> ChatMessage {
    ChatMessage::Tool {
        call_id: "m1".to_owned(),
        text: text.to_owned(),
    }
}

const LIST: &str =
    "- 01a274e3-32bc-7260-923e-694e162af318: « Rendez-vous » (once), next 2026-12-20 14:00";
const ID: &str = "01a274e3-32bc-7260-923e-694e162af318";

fn ids() -> Vec<String> {
    vec!["/id".to_owned()]
}

#[test]
fn an_id_the_model_made_up_is_not_run_and_the_model_is_told_to_list_first() {
    let messages = [listed(LIST)];
    let refused = by_pointers(cancel(&json!("r1")), &ids(), &messages).unwrap_err();
    assert!(refused.contains("\"r1\""), "{refused}");
    assert!(refused.contains("lists them first"), "{refused}");
}

#[test]
fn an_id_a_tool_gave_in_the_turn_runs() {
    let messages = [listed(LIST)];
    let call = by_pointers(cancel(&json!(ID)), &ids(), &messages).unwrap();
    assert_eq!(call.arguments["id"], ID);
}

#[test]
fn an_id_only_in_the_user_or_model_text_is_not_seen() {
    // Past turns reach the model as text only: an id said there was not
    // read from a tool of this request.
    let messages = [
        ChatMessage::User(vec![jarvis_protocol::ToolContent::Text {
            text: format!("annule {ID}"),
        }]),
        ChatMessage::Assistant {
            text: format!("Le rappel {ID}"),
            tool_calls: Vec::new(),
        },
    ];
    assert!(by_pointers(cancel(&json!(ID)), &ids(), &messages).is_err());
}

#[test]
fn a_tool_without_ids_is_never_held() {
    let call = by_pointers(cancel(&json!("r1")), &[], &[]).unwrap();
    assert_eq!(call.arguments["id"], "r1");
}

#[test]
fn an_id_left_out_is_the_tools_to_refuse() {
    let mut call = cancel(&json!("r1"));
    call.arguments = json!({});
    assert!(by_pointers(call, &ids(), &[]).is_ok());
}

#[test]
fn a_number_id_is_matched_as_its_text() {
    let messages = [listed("#42 Rendez-vous")];
    assert!(by_pointers(cancel(&json!(42)), &ids(), &messages).is_ok());
    assert!(by_pointers(cancel(&json!(4)), &ids(), &messages).is_err());
}

#[test]
fn an_id_counts_only_as_a_whole_word() {
    assert!(!contains_word("r12 et r10", "r1"));
    assert!(!contains_word("next 2026-12-01 09:00", "1"));
    assert!(!contains_word("id_r1", "r1"));
    assert!(contains_word("(r1)", "r1"));
    assert!(contains_word("r1", "r1"));
    assert!(contains_word("- r1: « Rendez-vous »", "r1"));
    assert!(!contains_word("anything", ""));
    assert!(!contains_word("a  b", " "));
}
