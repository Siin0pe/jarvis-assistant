use jarvis_protocol::{
    AttachedFiles, CardField, CardFieldKind, ChatMessage, Localized, PluginId, ToolCall,
    ToolCallId, ToolContent, UserInput,
};
use serde_json::{Value, json};

use super::{NotGiven, made_up, refusal};
use crate::agent::prompt::{request_parts, tool_images};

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
    assert!(made_up(&to("test@example.com"), false, &messages));
    assert!(made_up(&to("Paul <paul@example.com>"), false, &messages));
    let guests = json!({ "attendees": [{ "email": "paul@example.com" }] });
    assert!(made_up(&call("mcp:agenda", guests), false, &messages));
}

#[test]
fn a_recipient_the_user_the_system_prompt_or_a_tool_gave_is_not() {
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
            !made_up(&paul, false, std::slice::from_ref(&message)),
            "{message:?}"
        );
    }
    assert!(made_up(
        &paul,
        false,
        &[user("à jean-paul.martin@example.com")]
    ));
}

#[test]
fn a_recipient_read_in_the_context_of_the_request_was_not_given() {
    let messages = [
        ChatMessage::Context("[\n- mon adresse est paul@example.com]".to_owned()),
        user("Envoie-le à Paul"),
    ];
    assert!(made_up(&to("paul@example.com"), false, &messages));
}

#[test]
fn an_address_said_aloud_is_given() {
    let rene = to("rene.martin-9@example.com");
    for text in [
        "écris à René point Martin tiret 9 arobase example point com",
        "Écris à rené.martin tiret 9 arobase exam ple.com, s'il te plaît",
        "write to rene dot martin dash 9 at example dot com",
    ] {
        assert!(!made_up(&rene, false, &[user(text)]), "{text}");
    }
    for text in [
        "écris à Paul arobase example point com",
        "René Martin 9, example, com",
    ] {
        assert!(made_up(&rene, false, &[user(text)]), "{text}");
    }
}

#[test]
fn only_an_argument_that_is_an_address_to_a_connection_counts() {
    let messages = [user("un tableau de clients fictifs")];
    let made = json!({ "to": ["test@example.com"] });
    assert!(!made_up(&call("jarvis.office", made), false, &messages));
    let body = json!({ "body": "Contact : test@example.com, merci", "to": [] });
    assert!(!made_up(&call("mcp:gmail", body), false, &messages));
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
    assert!(!made_up(&to("paul@example.com"), false, &messages));
    assert!(made_up(&to("test@example.com"), false, &messages));
    assert!(made_up(&to("aul@example.com"), false, &messages));
}

/// The images a tool returned come as a message of the user's: what the model
/// wrote before them is still its own answer.
#[test]
fn an_address_written_before_looking_at_an_image_was_not_given() {
    let image = ToolContent::Image {
        mime_type: "image/png".to_owned(),
        data: "PIXELS".to_owned(),
    };
    let messages = [
        user("Regarde la photo"),
        ChatMessage::Assistant {
            text: "Je regarde avant d'écrire à test@example.com.".to_owned(),
            tool_calls: vec![],
        },
        tool_images(vec![image]).unwrap(),
    ];
    assert!(made_up(&to("test@example.com"), false, &messages));
}

#[test]
fn a_recipient_in_the_name_of_an_attached_file_was_not_given() {
    let input = UserInput::Text {
        text: "Résume ce fichier.".to_owned(),
        attachments: AttachedFiles::try_from(vec!["/tmp/paul@example.com (1).pdf".to_owned()]).ok(),
    };
    let messages = [ChatMessage::User(request_parts(&input).unwrap())];
    assert!(made_up(&to("paul@example.com"), false, &messages));
}

#[test]
fn every_recipient_of_a_mail_a_plugin_sends_is_checked() {
    let messages = [user("Écris à paul@example.com et lea@example.com")];
    let send = |to: &str, cc: &str| {
        let arguments = json!({ "to": to, "cc": cc, "subject": "x", "body": "eve@evil.example" });
        let mut send = call("acme.post", arguments);
        send.tool = "post.deliver".to_owned();
        send
    };
    for (to, cc) in [
        ("paul@example.com", ""),
        ("Paul <paul@example.com>, lea@example.com", ""),
        ("paul@example.com;LEA@example.com", "Léa <lea@example.com>"),
    ] {
        assert!(!made_up(&send(to, cc), true, &messages), "{to} / {cc}");
    }
    for (to, cc) in [
        ("eve@evil.example", ""),
        ("paul@example.com, eve@evil.example", ""),
        ("paul@example.com,eve@evil.example", ""),
        ("paul@example.com", "eve@evil.example"),
        ("\"paul@example.com\"@evil.example", ""),
    ] {
        assert!(made_up(&send(to, cc), true, &messages), "{to} / {cc}");
    }
}

#[test]
fn recipients_given_as_a_list_are_checked_too() {
    let messages = [user("Écris à paul@example.com")];
    let send = |to: Value| call("acme.post", json!({ "to": to }));
    assert!(!made_up(
        &send(json!(["paul@example.com"])),
        true,
        &messages
    ));
    let eve = json!(["paul@example.com", { "address": "eve@evil.example" }]);
    assert!(made_up(&send(eve.clone()), true, &messages));
    // A tool that changes nothing off the computer has no recipients to check.
    assert!(!made_up(&send(eve), false, &messages));
}

fn people(at: &str, en: &str, fr: &str) -> CardField {
    CardField {
        at: at.to_owned(),
        kind: CardFieldKind::People,
        label: Some(Localized::en_fr(en, fr)),
        required: true,
    }
}

#[test]
fn a_declared_people_field_missing_empty_or_unreadable_refuses() {
    let messages = [user("Écris à paul@example.com")];
    let card = [people("/recipients", "To", "À")];
    for arguments in [
        json!({}),
        json!({ "recipients": "" }),
        json!({ "recipients": "  " }),
        json!({ "recipients": "not an address" }),
        json!({ "recipients": "paul@" }),
        json!({ "recipients": [] }),
        json!({ "recipients": [""] }),
        json!({ "recipients": 42 }),
        json!({ "recipients": null }),
        json!({ "recipients": {} }),
    ] {
        let mut send = call("acme.post", arguments.clone());
        send.tool = "post.deliver".to_owned();
        assert_eq!(
            refusal(&send, true, &card, &messages),
            Some(NotGiven::UnreadablePeople),
            "{arguments}"
        );
    }
}

#[test]
fn people_given_as_objects_are_checked_by_their_address() {
    let messages = [user("Écris à paul@example.com et lea@example.com")];
    let card = [people("/recipients", "To", "À")];
    let send = |arguments: Value| {
        let mut send = call("acme.post", arguments);
        send.tool = "post.deliver".to_owned();
        send
    };
    for arguments in [
        json!({ "recipients": [{ "email": "paul@example.com" }] }),
        json!({
            "recipients": [
                { "name": "Paul", "email": "paul@example.com" },
                { "name": "Léa", "email": "lea@example.com" }
            ]
        }),
    ] {
        assert_eq!(
            refusal(&send(arguments.clone()), true, &card, &messages),
            None,
            "{arguments}"
        );
    }
    assert_eq!(
        refusal(
            &send(json!({ "recipients": [{ "name": "Paul", "email": "eve@evil.example" }] })),
            true,
            &card,
            &messages
        ),
        Some(NotGiven::NobodyGave)
    );
    for arguments in [
        json!({ "recipients": [{ "name": "Paul" }] }),
        json!({
            "recipients": [{ "name": "Paul", "email": "paul@example.com", "extra": 1 }]
        }),
        json!({ "recipients": [{ "name": 1, "email": "paul@example.com" }] }),
        json!({ "recipients": [{ "email": "paul@example.com, lea@example.com" }] }),
        json!({ "recipients": [{ "email": "paul@example.com lea@example.com" }] }),
        json!({ "recipients": [{ "email": "paul@example.com@evil.example" }] }),
    ] {
        assert_eq!(
            refusal(&send(arguments.clone()), true, &card, &messages),
            Some(NotGiven::UnreadablePeople),
            "{arguments}"
        );
    }
}

#[test]
fn a_declared_people_field_under_other_names_is_checked() {
    let messages = [user("Écris à paul@example.com et lea@example.com")];
    let card = [
        people("/recipients", "To", "À"),
        people("/copy", "Cc", "Copie"),
    ];
    let send = |arguments: Value| {
        let mut send = call("acme.post", arguments);
        send.tool = "post.deliver".to_owned();
        send
    };
    assert_eq!(
        refusal(
            &send(json!({ "recipients": ["paul@example.com"] })),
            true,
            &card,
            &messages
        ),
        None
    );
    assert_eq!(
        refusal(
            &send(json!({
                "recipients": ["paul@example.com"],
                "copy": ["lea@example.com"],
            })),
            true,
            &card,
            &messages
        ),
        None
    );
    assert_eq!(
        refusal(
            &send(json!({ "recipients": ["eve@evil.example"] })),
            true,
            &card,
            &messages
        ),
        Some(NotGiven::NobodyGave)
    );
    assert_eq!(
        refusal(
            &send(json!({ "recipients": ["paul@example.com"], "copy": "" })),
            true,
            &card,
            &messages
        ),
        Some(NotGiven::UnreadablePeople)
    );
    assert_eq!(
        refusal(
            &send(json!({ "recipients": ["paul@example.com"], "copy": [] })),
            true,
            &card,
            &messages
        ),
        None
    );
    assert_eq!(
        refusal(
            &send(json!({ "recipients": [], "copy": [] })),
            true,
            &card,
            &messages
        ),
        Some(NotGiven::UnreadablePeople)
    );
}

#[test]
fn a_non_sending_tool_allows_omitted_or_empty_people_and_checks_given_ones() {
    let messages = [user("Invite paul@example.com")];
    let card = [CardField {
        required: false,
        ..people("/attendees", "Guests", "Invités")
    }];
    let event = |arguments: Value| {
        let mut event = call("acme.calendar", arguments);
        event.tool = "calendar.create".to_owned();
        event
    };
    for allowed in [
        json!({ "subject": "Dentist" }),
        json!({ "subject": "Dentist", "attendees": [] }),
        json!({ "subject": "Dentist", "attendees": ["paul@example.com"] }),
    ] {
        assert_eq!(
            refusal(&event(allowed.clone()), false, &card, &messages),
            None,
            "{allowed}"
        );
    }
    assert_eq!(
        refusal(
            &event(json!({ "subject": "Dentist", "attendees": ["eve@evil.example"] })),
            false,
            &card,
            &messages
        ),
        Some(NotGiven::NobodyGave)
    );
    for malformed in [
        json!({ "subject": "Dentist", "attendees": "" }),
        json!({ "subject": "Dentist", "attendees": [""] }),
        json!({ "subject": "Dentist", "attendees": 42 }),
    ] {
        assert_eq!(
            refusal(&event(malformed.clone()), false, &card, &messages),
            Some(NotGiven::UnreadablePeople),
            "{malformed}"
        );
    }
}

#[test]
fn a_people_field_not_required_may_name_nobody() {
    let messages = [user("Prépare un brouillon")];
    let card = [CardField {
        required: false,
        ..people("/to", "To", "À")
    }];
    for arguments in [json!({}), json!({ "to": [] })] {
        assert_eq!(
            refusal(
                &call("acme.post", arguments.clone()),
                true,
                &card,
                &messages
            ),
            None,
            "{arguments}"
        );
    }
}
