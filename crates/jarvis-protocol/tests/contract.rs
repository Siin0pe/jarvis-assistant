//! Wire contract with the HUD and the CLI: names and shapes of messages (CDC §6.7).

use jarvis_protocol::{
    Command, CommandOutcome, Decision, EVENT_TYPES, Event, EventEnvelope, Hello, LatencyStats,
    ListenState, MemoryId, ModelHealth, ModelProfile, ModelProfileId, PROTOCOL_VERSION,
    PermissionReason, PermissionRequest, PermissionSettings, PipeFrame, PlanId, PlannedCall,
    PluginId, PluginState, ProfileKind, SessionId, ToolCall, ToolCallId, ToolContent, ToolPlan,
    ToolResult, TurnId, TurnStatus, UserDecision, UserInput, ValidationMode, VoiceEvent, VoiceMode,
    check_version,
};
use jarvis_protocol::{
    CoreSettings, HudView, Lang, Notice, NoticeAction, NoticeId, NoticeLevel, PermissionRule,
    RuleError, ToolPolicy, Undo, UpdateState, VoiceHealth,
};
use serde_json::json;

fn call() -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.delete".into(),
        arguments: json!({ "path": "a.txt" }),
        decision: None,
        summary: Some("Supprimer a.txt".into()),
    }
}

fn planned() -> PlannedCall {
    PlannedCall {
        call: call(),
        summary: "Supprimer a.txt".into(),
        read_only: false,
        reason: Some(PermissionReason::DeleteFile),
        needs_validation: true,
    }
}

fn plan() -> ToolPlan {
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![planned()],
        announcement: "Je vais supprimer a.txt.".into(),
    }
}

#[allow(clippy::unwrap_used, reason = "test helper")]
fn type_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).unwrap()["type"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
#[allow(clippy::too_many_lines, reason = "one case per event")]
fn events_use_spec_names() {
    let cases = [
        (
            Event::TurnStarted {
                input: UserInput::Text { text: "hi".into() },
            },
            "turn.started",
        ),
        (Event::TurnDelta { text: "h".into() }, "turn.delta"),
        (Event::ToolPlan { plan: plan() }, "tool.plan"),
        (Event::ToolCall { call: call() }, "tool.call"),
        (
            Event::ToolProgress {
                call_id: ToolCallId::new("c1"),
                message: None,
                progress: Some(3.0),
                total: Some(10.0),
            },
            "tool.progress",
        ),
        (
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("c1"),
                    content: vec![ToolContent::Text { text: "ok".into() }],
                    is_error: false,
                    undo: Some(Undo {
                        tool: "files.restore".into(),
                        arguments: json!({ "path": "a.txt" }),
                        label: "Restaurer a.txt".into(),
                    }),
                },
            },
            "tool.result",
        ),
        (
            Event::PermissionRequest {
                request: PermissionRequest { plan: plan() },
            },
            "permission.request",
        ),
        (
            Event::PermissionDecision {
                plan_id: PlanId::new("p1"),
                decision: UserDecision::AllowOnce,
                rejected: vec![],
            },
            "permission.decision",
        ),
        (
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats::default(),
                error: None,
            },
            "turn.ended",
        ),
        (
            Event::ListenState {
                state: ListenState::Paused,
            },
            "listen.state",
        ),
        (
            Event::TelemetryTick {
                vram_used_mib: Some(14_000),
                vram_total_mib: Some(24_576),
                gpu_percent: None,
                tokens_per_second: Some(31.5),
                last_first_word_ms: Some(1_200),
                context_used_tokens: 4_096,
                context_max_tokens: 32_768,
            },
            "telemetry.tick",
        ),
        (
            Event::PluginState {
                plugin_id: PluginId::new("jarvis.files"),
                state: PluginState::Restarting { attempt: 2 },
            },
            "plugin.state",
        ),
        (
            Event::ProfileChanged {
                profile: ModelProfileId::new("light"),
            },
            "profile.changed",
        ),
        (Event::SpeechState { speaking: true }, "speech.state"),
        (
            Event::ModelHealth {
                health: ModelHealth::Starting,
            },
            "model.health",
        ),
        (Event::VoiceOutput { enabled: false }, "voice.output"),
        (
            Event::ThemeChanged {
                plugin_id: Some(PluginId::new("jarvis.websearch")),
            },
            "theme.changed",
        ),
        (
            Event::Notice {
                notice: Notice {
                    id: NoticeId::new("n1"),
                    plugin_id: None,
                    level: NoticeLevel::Warning,
                    text: "Le plugin Mail a été désactivé après trois arrêts.".into(),
                    spoken: false,
                    actions: vec![],
                },
            },
            "notice",
        ),
        (
            Event::NoticeClosed {
                id: NoticeId::new("n1"),
            },
            "notice.closed",
        ),
        (
            Event::SettingsChanged {
                settings: CoreSettings::default(),
            },
            "settings.changed",
        ),
        (
            Event::UpdateState {
                state: UpdateState::Checking,
            },
            "update.state",
        ),
        (
            Event::VoiceHealth {
                health: VoiceHealth::Ready,
            },
            "voice.health",
        ),
        (
            Event::VoiceLevel {
                input: 0,
                output: 70,
            },
            "voice.level",
        ),
        (
            Event::UiShow {
                view: HudView::Fullscreen,
            },
            "ui.show",
        ),
    ];
    let names: Vec<String> = cases.iter().map(|(event, _)| type_of(event)).collect();
    for (event, name) in &cases {
        assert_eq!(type_of(event), *name);
    }
    // Widgets validate their event lists against EVENT_TYPES: keep it complete.
    let mut expected: Vec<&str> = EVENT_TYPES.to_vec();
    let mut got: Vec<&str> = names.iter().map(String::as_str).collect();
    expected.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, expected);
}

#[test]
fn voice_events_use_spec_names() {
    let turn = TurnId::new("t1");
    let cases = [
        (VoiceEvent::Wake, "voice.wake"),
        (
            VoiceEvent::Final {
                text: "bonjour".into(),
                lang: Lang::Fr,
                speech_end_ms: 1_796_302_800_000,
            },
            "voice.final",
        ),
        (VoiceEvent::BargeIn, "voice.bargein"),
        (
            VoiceEvent::TtsStarted {
                turn_id: turn.clone(),
            },
            "tts.started",
        ),
        (VoiceEvent::TtsEnded { turn_id: turn }, "tts.ended"),
        (VoiceEvent::SpeechStart, "voice.speech_start"),
        (
            VoiceEvent::Health {
                health: VoiceHealth::NoDevice,
            },
            "voice.health",
        ),
    ];
    for (event, name) in cases {
        assert_eq!(type_of(&event), name);
    }
}

#[test]
#[allow(clippy::too_many_lines, reason = "one case per command")]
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
        (
            Command::TurnSubmit {
                input: UserInput::Voice {
                    text: "hi".into(),
                    lang: Lang::En,
                },
            },
            "turn.submit",
        ),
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
        (Command::MemoryList, "memory.list"),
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
        (Command::ThemeSelect { plugin_id: None }, "theme.select"),
        (Command::VoiceOutput { enabled: false }, "voice.output"),
        (
            Command::HistoryList {
                query: None,
                before_ms: None,
                limit: 20,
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
        (
            Command::SettingsUpdate {
                settings: CoreSettings::default(),
            },
            "settings.update",
        ),
        (Command::AudioDevices, "audio.devices"),
        (Command::UpdateCheck, "update.check"),
        (Command::UpdateInstall, "update.install"),
        (Command::HudVisibility { visible: false }, "hud.visibility"),
    ];
    for (command, name) in cases {
        assert_eq!(type_of(&command), name);
    }
}

#[test]
fn envelope_matches_the_hud_shape() {
    let envelope = EventEnvelope {
        seq: 3,
        ts_ms: 1200,
        turn_id: Some(TurnId::new("t1")),
        event: Event::PermissionDecision {
            plan_id: PlanId::new("p1"),
            decision: UserDecision::AllowOnce,
            rejected: vec![ToolCallId::new("c2")],
        },
    };
    let value = serde_json::to_value(&envelope).unwrap();
    assert_eq!(
        value,
        json!({
            "seq": 3,
            "tsMs": 1200,
            "turnId": "t1",
            "event": {
                "type": "permission.decision",
                "planId": "p1",
                "decision": "allow_once",
                "rejected": ["c2"]
            }
        })
    );
    let back: EventEnvelope = serde_json::from_value(value).unwrap();
    assert_eq!(back, envelope);
}

#[test]
fn commands_from_the_hud_parse() {
    let submit =
        json!({ "type": "turn.submit", "input": { "source": "text", "text": "ouvre Word" } });
    assert_eq!(
        serde_json::from_value::<Command>(submit).unwrap(),
        Command::TurnSubmit {
            input: UserInput::Text {
                text: "ouvre Word".into()
            }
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
fn malformed_command_is_refused() {
    let snake_case_field = json!({ "type": "turn.interrupt", "turn_id": "t1" });
    assert!(serde_json::from_value::<Command>(snake_case_field).is_err());
    let unknown_type = json!({ "type": "turn.delete" });
    assert!(serde_json::from_value::<Command>(unknown_type).is_err());
}

#[test]
fn pipe_frames_are_tagged_by_kind() {
    let request = PipeFrame::Request {
        id: 1,
        command: Command::Status,
    };
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({ "kind": "request", "id": 1, "command": { "type": "status" } })
    );
    let reply = PipeFrame::Reply {
        id: 1,
        outcome: CommandOutcome::TurnStarted {
            turn_id: TurnId::new("t1"),
        },
    };
    assert_eq!(
        serde_json::to_value(&reply).unwrap(),
        json!({ "kind": "reply", "id": 1, "outcome": { "status": "turn_started", "turnId": "t1" } })
    );
    let hello: PipeFrame =
        serde_json::from_value(json!({ "kind": "hello", "protocolVersion": 1 })).unwrap();
    assert_eq!(
        hello,
        PipeFrame::Hello {
            protocol_version: 1
        }
    );
}

#[test]
fn model_profile_is_camel_case() {
    let profile = ModelProfile {
        name: ModelProfileId::new("standard"),
        kind: ProfileKind::Standard,
        base_url: "http://127.0.0.1:8080".into(),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: 32_768,
        local: true,
    };
    assert_eq!(
        serde_json::to_value(&profile).unwrap(),
        json!({
            "name": "standard", "kind": "standard", "baseUrl": "http://127.0.0.1:8080",
            "model": "model.gguf", "mmproj": null, "ctxSize": 32768, "local": true
        })
    );
}

#[test]
fn version_check() {
    assert!(check_version(Hello::default()).is_ok());
    let other: Hello =
        serde_json::from_value(json!({ "protocolVersion": PROTOCOL_VERSION + 1 })).unwrap();
    assert!(check_version(other).is_err());
}

#[test]
fn validation_settings_and_rules() {
    let settings: PermissionSettings = serde_json::from_value(json!({
        "revision": 2,
        "validation": "actions",
        "rules": [
            { "tool": "files.delete", "argument": "/path", "pattern": "C:\\\\Drafts\\\\*", "effect": "allow" },
            { "tool": "web.search", "argument": null, "pattern": null, "effect": "allow" }
        ],
        "protectedFolders": []
    }))
    .unwrap();
    assert_eq!(settings.validation, ValidationMode::Actions);
    assert_eq!(settings.rules[1].argument, None);
    assert_eq!(ValidationMode::default(), ValidationMode::Sensitive);
    // The old boolean is refused: a stale HUD cannot silently drop the mode.
    let old = json!({
        "revision": 2,
        "confirmationsEnabled": true,
        "rules": [],
        "protectedFolders": []
    });
    assert!(serde_json::from_value::<PermissionSettings>(old).is_err());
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
fn unknown_command_fields_are_refused() {
    // ADR-0007 §6: what the webview sends is checked strictly.
    let typo = json!({ "type": "turn.interrupt", "turnId": "t1", "force": true });
    assert!(serde_json::from_value::<Command>(typo).is_err());
    let ok = json!({ "type": "turn.interrupt", "turnId": "t1" });
    assert!(serde_json::from_value::<Command>(ok).is_ok());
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
fn core_settings_refuse_unknown_fields() {
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["idleTimeoutMs"], 8_000);
    value["wakeWord"] = json!("Friday");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}
