//! Wire contract of the commands (CDC §6.7): names from the spec, the HUD's
//! shapes parsed, malformed and unknown fields refused.

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Decision, MemoryId, ModelProfileId, PermissionSettings,
    PipeFrame, PlanId, PluginId, SessionId, TurnId, UserDecision, UserInput, ValidationMode,
    VoiceMode,
};
use jarvis_protocol::{
    HistoryCursor, HudScreen, HudView, Lang, MemoryCursor, MemoryItem, MemoryKind, Notice,
    NoticeAction, NoticeId, NoticeLevel, PageSize, PermissionRule, RuleError, ShortcutAction,
    Theme, ToolPolicy,
};
use serde_json::json;

#[path = "support/wire.rs"]
mod wire;

use wire::type_of;

#[test]
#[expect(clippy::too_many_lines, reason = "one case per command")]
fn commands_use_spec_names() {
    let plugin = || PluginId::new("jarvis.mail");
    let cases = [
        (Command::Status, "status"),
        (Command::ProfileList, "profile.list"),
        (Command::ListenWake, "listen.wake"),
        (
            Command::VoiceSetMode {
                mode: VoiceMode::Ptt,
            },
            "voice.set_mode",
        ),
        (Command::VoicePtt { pressed: true }, "voice.ptt"),
        (Command::TurnSubmit { text: "hi".into() }, "turn.submit"),
        (
            Command::TurnInterrupt {
                turn_id: TurnId::new("t1"),
            },
            "turn.interrupt",
        ),
        (
            Command::PermissionDecide {
                plan_id: PlanId::new("p1"),
                decision: UserDecision::Deny,
                rejected: vec![],
            },
            "permission.decide",
        ),
        (
            Command::ProfileSelect {
                profile: ModelProfileId::new("standard"),
            },
            "profile.select",
        ),
        (Command::PluginList, "plugin.list"),
        (
            Command::PluginEnable {
                plugin_id: plugin(),
            },
            "plugin.enable",
        ),
        (
            Command::PluginDisable {
                plugin_id: plugin(),
            },
            "plugin.disable",
        ),
        (Command::ListenPause, "listen.pause"),
        (Command::ListenStop, "listen.stop"),
        (
            Command::MemoryList {
                after: None,
                limit: PageSize::new(20).unwrap(),
            },
            "memory.list",
        ),
        (
            Command::MemoryForget {
                id: MemoryId::new("m1"),
            },
            "memory.forget",
        ),
        (Command::MemoryClear, "memory.clear"),
        (Command::SpeechStop, "speech.stop"),
        (
            Command::ToolRun {
                plugin_id: plugin(),
                tool: "mail.refresh".into(),
                arguments: json!({}),
                label: "Actualiser".into(),
            },
            "tool.run",
        ),
        (
            Command::PluginSettings {
                plugin_id: plugin(),
            },
            "plugin.settings",
        ),
        (
            Command::PluginConfigure {
                plugin_id: plugin(),
                values: [("region".to_owned(), None)].into(),
            },
            "plugin.configure",
        ),
        (
            Command::ThemeSelect {
                theme: Theme::default(),
            },
            "theme.select",
        ),
        (Command::VoiceOutput { enabled: false }, "voice.output"),
        (
            Command::HistoryList {
                query: None,
                after: None,
                limit: PageSize::new(20).unwrap(),
            },
            "history.list",
        ),
        (
            Command::HistoryGet {
                session_id: SessionId::new("s1"),
            },
            "history.get",
        ),
        (Command::PermissionSettings, "permission.settings"),
        (
            Command::PermissionUpdate {
                settings: PermissionSettings {
                    revision: 4,
                    validation: ValidationMode::Actions,
                    rules: vec![],
                    protected_folders: vec![r"C:\Windows".into()],
                    forbidden_folders: Vec::new(),
                },
            },
            "permission.update",
        ),
        (
            Command::NoticeDismiss {
                id: NoticeId::new("n1"),
            },
            "notice.dismiss",
        ),
        (Command::SettingsGet, "settings.get"),
        (Command::ShortcutList, "shortcut.list"),
        (
            Command::ShortcutSet {
                action: ShortcutAction::Pause,
                keys: "Alt+Shift+KeyP".into(),
            },
            "shortcut.set",
        ),
        (
            Command::SettingsUpdate {
                settings: Box::default(),
            },
            "settings.update",
        ),
        (Command::AudioDevices, "audio.devices"),
        (Command::UpdateCheck, "update.check"),
        (Command::UpdateInstall, "update.install"),
        (Command::HudVisibility { visible: false }, "hud.visibility"),
        (Command::ModelsDownload, "models.download"),
        (Command::ModelsPause, "models.pause"),
        (
            Command::HudShow {
                screen: HudScreen::Fullscreen,
                page: None,
            },
            "hud.show",
        ),
    ];
    for (command, name) in cases {
        assert_eq!(type_of(&command), name);
        // The name an error gives is the one on the wire.
        assert_eq!(command.name(), name);
    }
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
    let submit = json!({ "type": "turn.submit", "text": "ouvre Word" });
    assert_eq!(
        serde_json::from_value::<Command>(submit).unwrap(),
        Command::TurnSubmit {
            text: "ouvre Word".into()
        }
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
fn history_pages_with_a_cursor() {
    // JAR-69: the next page starts after a (last activity, session) pair,
    // not a time alone, so sessions sharing a millisecond are not skipped.
    let next = json!({
        "type": "history.list",
        "query": null,
        "after": { "updatedAtMs": 2000, "sessionId": "s1" },
        "limit": 20,
    });
    assert_eq!(
        serde_json::from_value::<Command>(next).unwrap(),
        Command::HistoryList {
            query: None,
            after: Some(HistoryCursor {
                updated_at_ms: 2_000,
                session_id: SessionId::new("s1"),
            }),
            limit: PageSize::new(20).unwrap(),
        }
    );
    // A page size out of range is refused when the command is read.
    for limit in [0, 101] {
        let wrong = json!({ "type": "history.list", "query": null, "after": null, "limit": limit });
        assert!(serde_json::from_value::<Command>(wrong).is_err(), "{limit}");
    }
    // The old paging field and unknown cursor fields are refused.
    let old = json!({ "type": "history.list", "query": null, "beforeMs": 2000, "limit": 20 });
    assert!(serde_json::from_value::<Command>(old).is_err());
    let typo = json!({
        "type": "history.list",
        "query": null,
        "after": { "updatedAtMs": 2000, "sessionId": "s1", "offset": 3 },
        "limit": 20,
    });
    assert!(serde_json::from_value::<Command>(typo).is_err());
}

#[test]
fn memory_pages_with_a_cursor_and_a_total() {
    // JAR-10: newest first, after a (date, item) pair; the answer counts
    // the whole memory for « 5 souvenirs affichés sur 38 » (JAR-153).
    let next = json!({
        "type": "memory.list",
        "after": { "createdAtMs": 2000, "id": "m1" },
        "limit": 5,
    });
    assert_eq!(
        serde_json::from_value::<Command>(next).unwrap(),
        Command::MemoryList {
            after: Some(MemoryCursor {
                created_at_ms: 2_000,
                id: MemoryId::new("m1"),
            }),
            limit: PageSize::new(5).unwrap(),
        }
    );
    for limit in [0, 101] {
        let wrong = json!({ "type": "memory.list", "after": null, "limit": limit });
        assert!(serde_json::from_value::<Command>(wrong).is_err(), "{limit}");
    }
    // The command of before JAR-10, with no page, is refused.
    assert!(serde_json::from_value::<Command>(json!({ "type": "memory.list" })).is_err());
    let item = MemoryItem {
        id: MemoryId::new("m2"),
        kind: MemoryKind::Request,
        content: "mets la musique".into(),
        source_session: Some(SessionId::new("s1")),
        created_at_ms: 1_000,
    };
    let answer = CommandOutcome::Memory {
        next: Some(MemoryCursor::after(&item)),
        items: vec![item],
        total: 38,
    };
    assert_eq!(
        serde_json::to_value(&answer).unwrap(),
        json!({
            "status": "memory",
            "items": [{
                "id": "m2",
                "kind": "request",
                "content": "mets la musique",
                "sourceSession": "s1",
                "createdAtMs": 1000,
            }],
            "total": 38,
            "next": { "createdAtMs": 1000, "id": "m2" },
        })
    );
    assert_eq!(
        serde_json::to_value(CommandOutcome::Rejected {
            error: CommandError::MemoryUnavailable
        })
        .unwrap(),
        json!({ "status": "rejected", "error": { "code": "memory_unavailable" } })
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
    let both = json!({ "type": "turn.submit", "text": "salut", "input": { "source": "text" } });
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
    let ok =
        json!({ "kind": "request", "id": 1, "command": { "type": "turn.submit", "text": "hi" } });
    assert_eq!(
        serde_json::from_value::<PipeFrame>(ok).unwrap(),
        PipeFrame::Request {
            id: 1,
            command: Command::TurnSubmit { text: "hi".into() },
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
fn always_allow_never_covers_a_whole_confirmed_tool() {
    let policy: ToolPolicy = toml::from_str(
        "name = \"mail.send\"\nconfirm = \"send_mail\"\nsummary = \"Envoyer à {/to}\"",
    )
    .unwrap();
    let rule = |argument: Option<&str>, pattern: Option<&str>, effect| PermissionRule {
        tool: "mail.send".into(),
        argument: argument.map(Into::into),
        pattern: pattern.map(Into::into),
        effect,
    };
    assert_eq!(
        rule(None, None, Decision::Allow).check(Some(&policy)),
        Err(RuleError::WholeConfirmedTool("mail.send".into()))
    );
    assert!(
        rule(None, None, Decision::Deny)
            .check(Some(&policy))
            .is_ok()
    );
    assert!(
        rule(Some("/to"), Some("paul@example.com"), Decision::Allow)
            .check(Some(&policy))
            .is_ok()
    );
    assert!(matches!(
        rule(Some("/to"), None, Decision::Allow).check(Some(&policy)),
        Err(RuleError::Incomplete(_))
    ));
    assert!(matches!(
        rule(Some("to"), Some("x"), Decision::Allow).check(Some(&policy)),
        Err(RuleError::BadPointer(_))
    ));
    // A tool that asks nothing may be allowed as a whole.
    assert!(rule(None, None, Decision::Allow).check(None).is_ok());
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
