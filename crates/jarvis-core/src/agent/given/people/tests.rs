use jarvis_protocol::{
    AttachedFiles, ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent, UserInput,
};
use serde_json::{Value, json};

use super::made_up;
use crate::agent::prompt::request_parts;

fn call(owner: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(owner),
        tool: "create_draft".to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

fn to(address: &str) -> ToolCall {
    call("mcp:gmail", json!({ "to": [address], "subject": "Test" }))
}

fn user(text: &str) -> ChatMessage {
    ChatMessage::User(vec![ToolContent::Text {
        text: text.to_owned(),
    }])
}

#[test]
fn a_recipient_nobody_gave_is_made_up() {
    let messages = [
        user("Fais ce que tu veux, tu testes"),
        ChatMessage::Assistant {
            text: "J'écris à test@example.com ?".to_owned(),
            tool_calls: vec![],
        },
    ];
    assert!(made_up(&to("test@example.com"), &messages));
    assert!(made_up(&to("Paul <paul@example.com>"), &messages));
    let guests = json!({ "attendees": [{ "email": "paul@example.com" }] });
    assert!(made_up(&call("mcp:agenda", guests), &messages));
}

#[test]
fn a_recipient_the_user_a_memory_or_a_tool_gave_is_not() {
    let paul = to("Paul.Martin@example.com");
    for message in [
        user("Écris à paul.martin@example.com."),
        ChatMessage::System("Paul's address is paul.martin@example.com".to_owned()),
        ChatMessage::Tool {
            call_id: "m1".to_owned(),
            text: r#"{"from":"Paul <paul.martin@example.com>"}"#.to_owned(),
        },
    ] {
        assert!(
            !made_up(&paul, std::slice::from_ref(&message)),
            "{message:?}"
        );
    }
    assert!(made_up(&paul, &[user("à jean-paul.martin@example.com")]));
}

#[test]
fn an_address_said_aloud_is_given() {
    let rene = to("rene.martin-9@example.com");
    for text in [
        "écris à René point Martin tiret 9 arobase example point com",
        "Écris à rené.martin tiret 9 arobase exam ple.com, s'il te plaît",
        "write to rene dot martin dash 9 at example dot com",
    ] {
        assert!(!made_up(&rene, &[user(text)]), "{text}");
    }
    for text in [
        "écris à Paul arobase example point com",
        "René Martin 9, example, com",
    ] {
        assert!(made_up(&rene, &[user(text)]), "{text}");
    }
}

#[test]
fn only_an_argument_that_is_an_address_to_a_connection_counts() {
    let messages = [user("un tableau de clients fictifs")];
    let made = json!({ "to": ["test@example.com"] });
    assert!(!made_up(&call("jarvis.office", made), &messages));
    let body = json!({ "body": "Contact : test@example.com, merci", "to": [] });
    assert!(!made_up(&call("mcp:gmail", body), &messages));
}

/// « Celle avec un u » after a list of addresses: the user read it there.
#[test]
fn an_address_shown_in_an_earlier_answer_is_known_and_one_of_this_answer_is_not() {
    let answer = |text: &str| ChatMessage::Assistant {
        text: text.to_owned(),
        tool_calls: vec![],
    };
    let messages = [
        user("Cherche mon adresse"),
        answer("J'ai trouvé **paul@example.com** et marie@example.com."),
        user("Celle avec un p"),
        answer("J'écris à test@example.com."),
    ];
    assert!(!made_up(&to("paul@example.com"), &messages));
    assert!(made_up(&to("test@example.com"), &messages));
    assert!(made_up(&to("aul@example.com"), &messages));
}

#[test]
fn a_recipient_in_the_name_of_an_attached_file_was_not_given() {
    let input = UserInput::Text {
        text: "Résume ce fichier.".to_owned(),
        attachments: AttachedFiles::try_from(vec!["/tmp/paul@example.com (1).pdf".to_owned()]).ok(),
    };
    let messages = [ChatMessage::User(
        request_parts(&input, jarvis_protocol::Lang::Fr).unwrap(),
    )];
    assert!(made_up(&to("paul@example.com"), &messages));
}

#[test]
fn every_recipient_of_the_mail_plugin_is_checked() {
    let messages = [user("Écris à paul@example.com et lea@example.com")];
    let send = |to: &str, cc: &str| {
        let arguments = json!({ "to": to, "cc": cc, "subject": "x", "body": "eve@evil.example" });
        let mut send = call("jarvis.mail", arguments);
        send.tool = "mail.send".to_owned();
        send
    };
    for (to, cc) in [
        ("paul@example.com", ""),
        ("Paul <paul@example.com>, lea@example.com", ""),
        ("paul@example.com;LEA@example.com", "Léa <lea@example.com>"),
    ] {
        assert!(!made_up(&send(to, cc), &messages), "{to} / {cc}");
    }
    for (to, cc) in [
        ("eve@evil.example", ""),
        ("paul@example.com, eve@evil.example", ""),
        ("paul@example.com,eve@evil.example", ""),
        ("paul@example.com", "eve@evil.example"),
        ("\"paul@example.com\"@evil.example", ""),
    ] {
        assert!(made_up(&send(to, cc), &messages), "{to} / {cc}");
    }
}
