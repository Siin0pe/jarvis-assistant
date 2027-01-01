use jarvis_protocol::{PluginId, ToolCallId};
use serde_json::json;

use super::{
    CONNECTION_OWNER_PREFIX, ChatMessage, Names, ToolCall, Value, by_pointers, contains_word,
    earlier_ids, name_by_pointers,
};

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
    "- 01a274e3-32bc-7260-923e-694e162af318: « Rendez-vous » (once), rings 2026-12-20 14:00";
const ID: &str = "01a274e3-32bc-7260-923e-694e162af318";

fn ids() -> Vec<String> {
    vec!["/id".to_owned()]
}

#[test]
fn an_id_the_model_made_up_is_not_run_and_the_model_is_told_to_list_first() {
    let messages = [listed(LIST)];
    let refused = by_pointers(cancel(&json!("r1")), &ids(), false, &messages).unwrap_err();
    assert!(!refused.contains("r1"), "{refused}");
    assert!(
        refused.contains("from the tool that lists them"),
        "{refused}"
    );
}

#[test]
fn an_id_a_tool_gave_in_the_turn_runs() {
    let messages = [listed(LIST)];
    let checked = by_pointers(cancel(&json!(ID)), &ids(), false, &messages).unwrap();
    assert_eq!(checked.call.arguments["id"], ID);
    assert!(!checked.from_earlier);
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
    assert!(by_pointers(cancel(&json!(ID)), &ids(), false, &messages).is_err());
}

#[test]
fn a_tool_without_ids_is_never_held() {
    let checked = by_pointers(cancel(&json!("r1")), &[], false, &[]).unwrap();
    assert_eq!(checked.call.arguments["id"], "r1");
    assert!(!checked.from_earlier);
}

#[test]
fn an_id_left_out_is_the_tools_to_refuse() {
    let mut call = cancel(&json!("r1"));
    call.arguments = json!({});
    assert!(by_pointers(call, &ids(), false, &[]).is_ok());
}

#[test]
fn a_number_id_is_matched_as_its_text() {
    let messages = [listed("#42 Rendez-vous")];
    assert!(by_pointers(cancel(&json!(42)), &ids(), false, &messages).is_ok());
    assert!(by_pointers(cancel(&json!(4)), &ids(), false, &messages).is_err());
}

#[test]
fn an_id_counts_only_as_a_whole_word() {
    assert!(!contains_word("r12 et r10", "r1"));
    assert!(!contains_word("rings 2026-12-01 09:00", "1"));
    assert!(!contains_word("id_r1", "r1"));
    assert!(contains_word("(r1)", "r1"));
    assert!(contains_word("r1", "r1"));
    assert!(contains_word("- r1: « Rendez-vous »", "r1"));
    assert!(!contains_word("anything", ""));
    assert!(!contains_word("a  b", " "));
}

fn names_with(plugin: &str, pairs: &[(&str, &str)]) -> Names {
    let mut names = Names::default();
    let plugin = PluginId::new(plugin);
    for (id, name) in pairs {
        names.record(&plugin, (*id).to_owned(), (*name).to_owned());
    }
    names
}

#[test]
fn the_name_of_an_id_is_the_one_its_plugin_gave() {
    let call = cancel(&json!(ID));
    let names = names_with("jarvis.reminders", &[(ID, "Rendez-vous")]);
    assert_eq!(name_by_pointers(&call, &ids(), &names), Some("Rendez-vous"));
    assert_eq!(
        names_with("jarvis.reminders", &[]).get(&call.plugin_id, ID),
        None
    );
}

#[test]
fn a_name_of_another_plugin_does_not_name_this_call() {
    let call = cancel(&json!(ID));
    let other = names_with("jarvis.notes", &[(ID, "Rendez-vous")]);
    assert_eq!(name_by_pointers(&call, &ids(), &other), None);
}

#[test]
fn a_window_name_may_hold_quotes() {
    let close = |id: &str| ToolCall {
        id: ToolCallId::new("t1.3"),
        plugin_id: PluginId::new("jarvis.system"),
        tool: "system.close_window".to_owned(),
        arguments: json!({ "id": id }),
        decision: None,
        summary: None,
        label: None,
    };
    let windows = listed(
        "Open windows, Jarvis's own left out, the front one first:\n\
         - w10: « Word: Rapport annuel »\n\
         - w42: « Music: A song » (minimized)\n\
         - w9: « Browser: Lire « Dune » — Notes » (minimized)",
    );
    let messages = [windows];
    assert!(by_pointers(close("w42"), &ids(), false, &messages).is_ok());
    assert!(by_pointers(close("w4"), &ids(), false, &messages).is_err());
    let names = names_with(
        "jarvis.system",
        &[
            ("w10", "Word: Rapport annuel"),
            ("w42", "Music: A song"),
            ("w9", "Browser: Lire « Dune » — Notes"),
        ],
    );
    assert_eq!(
        name_by_pointers(&close("w10"), &ids(), &names),
        Some("Word: Rapport annuel")
    );
    assert_eq!(
        name_by_pointers(&close("w42"), &ids(), &names),
        Some("Music: A song")
    );
    assert_eq!(
        name_by_pointers(&close("w9"), &ids(), &names),
        Some("Browser: Lire « Dune » — Notes")
    );
}

#[test]
fn an_object_not_surely_named_has_no_name() {
    let call = cancel(&json!(ID));
    assert_eq!(name_by_pointers(&call, &ids(), &Names::default()), None);
    let mut names = Names::default();
    let plugin = call.plugin_id.clone();
    names.record(&plugin, ID.to_owned(), "Rendez-vous".to_owned());
    names.record(&plugin, ID.to_owned(), "Autre chose".to_owned());
    assert_eq!(name_by_pointers(&call, &ids(), &names), None);
    let names = names_with("jarvis.reminders", &[(ID, "Rendez-vous")]);
    assert_eq!(name_by_pointers(&call, &[], &names), None);
}

#[test]
fn a_refused_id_is_refused_again_once_the_model_read_why() {
    let call = ToolCall {
        id: ToolCallId::new("t1.1"),
        plugin_id: PluginId::new("jarvis.reminders"),
        tool: "reminders.cancel".to_owned(),
        arguments: serde_json::json!({ "id": "made-up-1" }),
        decision: None,
        summary: None,
        label: None,
    };
    let pointers = ["/id".to_owned()];
    // A copy: the model asks the same call twice.
    let why = by_pointers(call.clone(), &pointers, false, &[]).unwrap_err();
    let read = ChatMessage::Tool {
        call_id: "t1.1".to_owned(),
        text: why,
    };
    assert!(by_pointers(call, &pointers, false, &[read]).is_err());
}

#[test]
fn an_id_of_an_earlier_request_serves_a_lookup_and_never_a_change() {
    let earlier = earlier_ids::given(&format!(r#"{{"id":"{ID}"}}"#), 1_000).unwrap();
    let messages = [listed(&earlier)];
    let lookup = by_pointers(cancel(&json!(ID)), &ids(), true, &messages).unwrap();
    assert!(!lookup.from_earlier);
    assert!(by_pointers(cancel(&json!(ID)), &ids(), false, &messages).is_err());
    assert!(by_pointers(cancel(&json!("made-up")), &ids(), true, &messages).is_err());
}

#[test]
fn a_replayed_plugin_id_allows_a_change_marked_earlier_and_matches_keys_only() {
    let map =
        std::collections::BTreeMap::from([(ID.to_owned(), "Appeler le garage n2".to_owned())]);
    let (replayed, _) = earlier_ids::given_named(&map, 1_000).unwrap();
    let messages = [listed(&replayed)];

    // A change using the replayed key passes and is flagged `from_earlier`.
    let change = by_pointers(cancel(&json!(ID)), &ids(), false, &messages).unwrap();
    assert!(change.from_earlier);

    // A lookup using the replayed key passes without forcing a card.
    let lookup = by_pointers(cancel(&json!(ID)), &ids(), true, &messages).unwrap();
    assert!(!lookup.from_earlier);

    // A token inside the free-text name never counts as an id.
    assert!(by_pointers(cancel(&json!("n2")), &ids(), false, &messages).is_err());
    assert!(by_pointers(cancel(&json!("n2")), &ids(), true, &messages).is_err());

    // When the same id is also read in the current turn, it is not marked earlier.
    let both = [listed(&replayed), listed(LIST)];
    let refreshed = by_pointers(cancel(&json!(ID)), &ids(), false, &both).unwrap();
    assert!(!refreshed.from_earlier);
}

#[test]
fn an_online_account_never_matches_a_replayed_plugin_id() {
    let map = std::collections::BTreeMap::from([(ID.to_owned(), "Garage".to_owned())]);
    let (replayed, _) = earlier_ids::given_named(&map, 1_000).unwrap();
    let messages = [listed(&replayed)];

    let mut online = cancel(&json!(ID));
    online.plugin_id = PluginId::new(format!("{CONNECTION_OWNER_PREFIX}1"));
    assert!(by_pointers(online.clone(), &ids(), false, &messages).is_err());
    assert!(by_pointers(online, &ids(), true, &messages).is_err());
}

#[test]
fn earlier_names_keep_the_latest_and_yield_to_current_turn_names() {
    let plugin = PluginId::new("jarvis.reminders");
    let mut earlier = earlier_ids::ReplayedNames::default();
    earlier.record(&plugin, ID.to_owned(), "Ancien nom".to_owned());
    earlier.record(&plugin, ID.to_owned(), "Nouveau nom".to_owned());

    let mut names = Names::default();
    names.set_earlier(earlier);
    assert_eq!(names.get(&plugin, ID), Some("Nouveau nom"));

    // Current-turn name replaces the earlier name without erasing it as a conflict.
    names.record(&plugin, ID.to_owned(), "Nom frais".to_owned());
    assert_eq!(names.get(&plugin, ID), Some("Nom frais"));

    // Two conflicting names in the current turn still erase to `None`.
    names.record(&plugin, ID.to_owned(), "Autre nom".to_owned());
    assert_eq!(names.get(&plugin, ID), None);
}
