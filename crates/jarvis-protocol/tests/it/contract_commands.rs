//! Wire contract of the commands (CDC §6.7): the HUD's shapes parsed,
//! malformed and unknown fields refused. The names, one case per command, are
//! in `contract_command_names.rs`.

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Decision, PipeFrame, PlanId, PluginId, UserDecision,
    UserInput,
};
use jarvis_protocol::{
    HudScreen, HudView, Lang, Notice, NoticeAction, NoticeId, NoticeLevel, PermissionRule,
    ShortcutAction,
};
use serde_json::json;

#[test]
fn the_voices_and_their_test_keep_the_huds_shapes() {
    // The settings' voice list and « Tester la voix ».
    let test: Command =
        serde_json::from_value(json!({ "type": "voice.test", "lang": "en" })).unwrap();
    assert_eq!(test, Command::VoiceTest { lang: Lang::En });
    assert!(
        serde_json::from_value::<Command>(json!({ "type": "voice.test", "lang": "de" })).is_err()
    );
    assert!(
        serde_json::from_value::<Command>(
            json!({ "type": "voice.test", "lang": "fr", "voice": "x" })
        )
        .is_err()
    );
    assert_eq!(
        serde_json::to_value(CommandOutcome::Voices {
            voices: vec![jarvis_protocol::VoiceInfo {
                id: "pocket-tts-fr-estelle".to_owned(),
                lang: Lang::Fr,
                name: "Estelle".to_owned(),
                installed: true,
            }]
        })
        .unwrap()["voices"][0],
        json!({
            "id": "pocket-tts-fr-estelle",
            "lang": "fr",
            "name": "Estelle",
            "installed": true,
        })
    );
    assert_eq!(
        serde_json::to_value(CommandOutcome::Rejected {
            error: CommandError::VoiceUnavailable {
                reason: "no voice for en".to_owned()
            }
        })
        .unwrap(),
        json!({
            "status": "rejected",
            "error": { "code": "voice_unavailable", "reason": "no voice for en" },
        })
    );
}

#[test]
fn a_command_no_service_handles_yet_is_refused_by_name() {
    let error = CommandError::Unavailable {
        command: Command::PluginList.name().to_owned(),
    };
    assert_eq!(
        serde_json::to_value(CommandOutcome::Rejected {
            error: error.clone()
        })
        .unwrap(),
        json!({
            "status": "rejected",
            "error": { "code": "unavailable", "command": "plugin.list" }
        })
    );
    assert_eq!(error.to_string(), "plugin.list is not available yet");
}

#[test]
fn commands_from_the_hud_parse() {
    let submit = json!({ "type": "turn.submit", "text": "ouvre Word", "attachments": null });
    assert_eq!(
        serde_json::from_value::<Command>(submit).unwrap(),
        Command::typed("ouvre Word".into())
    );
    // `rejected` may be left out.
    let decide = json!({ "type": "permission.decide", "planId": "p1", "decision": "deny" });
    assert_eq!(
        serde_json::from_value::<Command>(decide).unwrap(),
        Command::PermissionDecide {
            plan_id: PlanId::new("p1"),
            decision: UserDecision::Deny,
            rejected: vec![],
        }
    );
    let pause = json!({ "type": "listen.pause" });
    assert_eq!(
        serde_json::from_value::<Command>(pause).unwrap(),
        Command::ListenPause
    );
}

#[test]
fn malformed_command_is_refused() {
    let snake_case_field = json!({ "type": "turn.interrupt", "turn_id": "t1" });
    assert!(serde_json::from_value::<Command>(snake_case_field).is_err());
    let unknown_type = json!({ "type": "turn.delete" });
    assert!(serde_json::from_value::<Command>(unknown_type).is_err());
}

#[test]
fn unknown_command_fields_are_refused() {
    // ADR-0007 §6: what the webview sends is checked strictly.
    let typo = json!({ "type": "turn.interrupt", "turnId": "t1", "force": true });
    assert!(serde_json::from_value::<Command>(typo).is_err());
    let ok = json!({ "type": "turn.interrupt", "turnId": "t1" });
    assert!(serde_json::from_value::<Command>(ok).is_ok());
}

#[test]
fn turn_submit_carries_only_typed_text() {
    // ADR-0007 §6: the HUD or the CLI never passes a request off as a
    // spoken notice (read back to the model as Jarvis's own words), a
    // plugin's action or a transcript; the core builds those itself.
    let sources = [
        json!({ "source": "notice", "pluginId": "jarvis.reminders", "text": "Rappel" }),
        json!({ "source": "action", "pluginId": "jarvis.mail", "text": "Envoyer" }),
        json!({ "source": "voice", "text": "salut", "lang": "fr" }),
        json!({ "source": "text", "text": "salut" }),
    ];
    for input in sources {
        let submit = json!({ "type": "turn.submit", "input": input });
        assert!(
            serde_json::from_value::<Command>(submit).is_err(),
            "{input} accepted"
        );
    }
    let both = json!({ "type": "turn.submit", "text": "salut", "attachments": null, "input": { "source": "text" } });
    assert!(serde_json::from_value::<Command>(both).is_err());
}

#[test]
fn unknown_user_input_fields_are_refused() {
    let evil = json!({ "source": "text", "text": "hi", "evil": 1 });
    assert!(serde_json::from_value::<UserInput>(evil).is_err());
    let lang = json!({ "source": "voice", "text": "hi", "lang": "en", "pluginId": "x" });
    assert!(serde_json::from_value::<UserInput>(lang).is_err());
    let ok = json!({ "source": "voice", "text": "hi", "lang": "en" });
    assert_eq!(
        serde_json::from_value::<UserInput>(ok).unwrap(),
        UserInput::Voice {
            text: "hi".into(),
            lang: Lang::En
        }
    );
}

#[test]
fn unknown_pipe_frame_fields_are_refused() {
    let hello = json!({ "kind": "hello", "protocolVersion": 3, "x": 1 });
    assert!(serde_json::from_value::<PipeFrame>(hello).is_err());
    let request = json!({
        "kind": "request",
        "id": 1,
        "command": { "type": "status" },
        "priority": "high",
    });
    assert!(serde_json::from_value::<PipeFrame>(request).is_err());
    // A field unknown inside the command is refused too.
    let nested = json!({
        "kind": "request",
        "id": 1,
        "command": { "type": "turn.interrupt", "turnId": "t1", "x": 1 },
    });
    assert!(serde_json::from_value::<PipeFrame>(nested).is_err());
    let ok = json!({ "kind": "request", "id": 1, "command": { "type": "turn.submit", "text": "hi", "attachments": null } });
    assert_eq!(
        serde_json::from_value::<PipeFrame>(ok).unwrap(),
        PipeFrame::Request {
            id: 1,
            command: Command::typed("hi".into()),
        }
    );
}

#[test]
fn notice_actions_run_the_plugins_tools() {
    let notice = Notice {
        id: NoticeId::new("n1"),
        plugin_id: Some(PluginId::new("jarvis.reminders")),
        level: NoticeLevel::Info,
        text: "Rappel : appeler Paul.".into(),
        spoken: true,
        actions: vec![NoticeAction {
            label: "C'est fait".into(),
            tool: "reminders.done".into(),
            arguments: json!({ "id": "rem-1" }),
        }],
    };
    let value = serde_json::to_value(&notice).unwrap();
    assert_eq!(value["actions"][0]["tool"], "reminders.done");
    assert_eq!(serde_json::from_value::<Notice>(value).unwrap(), notice);
}

#[test]
fn every_tool_may_be_allowed_as_a_whole() {
    // « Toujours », « Demander » and « Jamais » on a tool that sends a mail.
    for effect in [Decision::Allow, Decision::Ask, Decision::Deny] {
        let rule = PermissionRule {
            tool: "mail.send".into(),
            effect,
        };
        assert!(rule.check().is_ok(), "{effect:?}");
    }
}

#[test]
fn shortcut_set_carries_the_action_and_the_keys() {
    let command: Command = serde_json::from_value(json!({
        "type": "shortcut.set",
        "action": "wake",
        "keys": "Control+Alt+KeyJ"
    }))
    .unwrap();
    assert_eq!(
        command,
        Command::ShortcutSet {
            action: ShortcutAction::Wake,
            keys: "Control+Alt+KeyJ".into(),
        }
    );
    // An action Jarvis has no shortcut for, or an extra field, is refused.
    for bad in [
        json!({ "type": "shortcut.set", "action": "mute", "keys": "Alt+KeyM" }),
        json!({ "type": "shortcut.set", "action": "wake", "keys": "Alt+KeyM", "global": true }),
    ] {
        assert!(serde_json::from_value::<Command>(bad).is_err());
    }
}

#[test]
fn hud_show_carries_a_screen_and_a_page_only() {
    let command: Command = serde_json::from_value(json!({
        "type": "hud.show",
        "screen": "settings",
        "page": "listening"
    }))
    .unwrap();
    assert_eq!(
        command,
        Command::HudShow {
            screen: HudScreen::Settings,
            page: Some("listening".into())
        }
    );
    // An unknown field is refused, with a screen that takes no page too.
    for extra in [json!({ "x": 1 }), json!({ "pluginId": "p" })] {
        let mut wire = json!({ "type": "hud.show", "screen": "orb", "page": null });
        wire.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        assert!(serde_json::from_value::<Command>(wire).is_err());
    }
    // A widget is not a screen.
    let widget = json!({ "type": "hud.show", "screen": "widget", "page": null });
    assert!(serde_json::from_value::<Command>(widget).is_err());
}

#[test]
fn a_page_is_for_the_settings_only() {
    assert_eq!(
        HudScreen::Settings.view(None),
        Some(HudView::Settings { page: None })
    );
    assert_eq!(HudScreen::Orb.view(None), Some(HudView::Orb));
    assert_eq!(HudScreen::History.view(Some("model".into())), None);
}

#[test]
fn submit_accepts_paths_separately_and_refuses_reader_instructions() {
    let wire = json!({"type":"turn.submit", "text":"Read", "attachments":["/tmp/file.pdf"]});
    let command = serde_json::from_value::<Command>(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(command).unwrap(), wire);
    assert!(
        serde_json::from_value::<Command>(json!({"type":"turn.submit","text":"Read",
        "attachments":[{"path":"/tmp/file.pdf","reader":"other"}]}))
        .is_err()
    );
}

#[test]
fn a_command_says_null_and_leaves_no_optional_field_out() {
    let settings = serde_json::to_value(Command::SettingsUpdate {
        settings: Box::default(),
    })
    .unwrap();
    let theme = json!({
        "type": "theme.select",
        "theme": { "pluginId": null, "appearance": "dark" }
    });
    let memory = json!({ "type": "memory.list", "after": null, "limit": 10 });
    let history = json!({ "type": "history.list", "query": null, "after": null, "limit": 10 });
    let show = json!({ "type": "hud.show", "screen": "orb", "page": null });
    let check = json!({ "type": "modelsFolder.check", "folder": null });
    let folder_move = json!({ "type": "modelsFolder.move", "folder": null });
    let submit = json!({ "type": "turn.submit", "text": "hi", "attachments": null });
    let connection = json!({
        "type": "connection.add",
        "name": "Notion",
        "url": "https://mcp.example.com/mcp",
        "publisher": null
    });
    for (command, parent, key) in [
        (&settings, "/settings", "inputDevice"),
        (&settings, "/settings", "quietHours"),
        (&settings, "/settings/display", "screen"),
        (&settings, "/settings/display", "resolution"),
        (&settings, "/settings/display", "windowSize"),
        (&theme, "/theme", "pluginId"),
        (&memory, "", "after"),
        (&history, "", "query"),
        (&history, "", "after"),
        (&show, "", "page"),
        (&check, "", "folder"),
        (&folder_move, "", "folder"),
        (&connection, "", "publisher"),
        (&submit, "", "attachments"),
    ] {
        let mut wire = command.clone();
        let parsed = serde_json::from_value::<Command>(wire.clone());
        assert!(parsed.is_ok(), "{wire}: {parsed:?}");
        let fields = wire.pointer_mut(parent).unwrap().as_object_mut().unwrap();
        assert_eq!(fields.remove(key), Some(serde_json::Value::Null), "{key}");
        let refused = serde_json::from_value::<Command>(wire).unwrap_err();
        assert!(refused.to_string().contains(key), "{key}: {refused}");
    }
}
