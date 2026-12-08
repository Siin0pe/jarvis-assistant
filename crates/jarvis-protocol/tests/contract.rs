//! Wire contract with the HUD and the CLI (CDC §6.7): events, the envelope,
//! the pipe frames, the version check and the settings types. Commands are
//! in `contract_commands.rs`.

use jarvis_protocol::{
    AlwaysOffer, Command, CommandOutcome, EVENT_TYPES, Event, EventEnvelope, Hello, InstallPhase,
    LatencyStats, ListenState, ModelHealth, ModelInstall, ModelProfile, ModelProfileId,
    PROTOCOL_VERSION, PermissionReason, PermissionRequest, PermissionSettings, PipeFrame, PlanId,
    PlannedCall, PluginId, PluginState, ProfileKind, ToolCall, ToolCallId, ToolContent, ToolPlan,
    ToolResult, TurnId, TurnStatus, UserDecision, UserInput, ValidationMode, VoiceEvent,
    check_version,
};
use jarvis_protocol::{
    Appearance, CoreSettings, HudView, Lang, Notice, NoticeId, NoticeLevel, ShortcutAction,
    ShortcutState, ShortcutStatus, Shortcuts, Theme, Undo, UpdateState, VoiceHealth, WakeSource,
};
use serde_json::json;

#[path = "support/wire.rs"]
mod wire;

use wire::type_of;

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
        value: Some("C:\\Users\\me\\a.txt".into()),
        folder: None,
        always: AlwaysOffer::Value,
    }
}

fn plan() -> ToolPlan {
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![planned()],
        announcement: "Je vais supprimer a.txt.".into(),
        untrusted_sources: Vec::new(),
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "one case per event")]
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
                request: PermissionRequest::new(plan()),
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
            Event::ListenWoke {
                source: WakeSource::WakeWord,
            },
            "listen.woke",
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
            Event::ShortcutsState {
                shortcuts: vec![ShortcutStatus {
                    action: ShortcutAction::Wake,
                    keys: "Control+Space".into(),
                    state: ShortcutState::Refused,
                }],
            },
            "shortcuts.state",
        ),
        (
            Event::ThemeChanged {
                theme: Theme {
                    plugin_id: Some(PluginId::new("jarvis.websearch")),
                    appearance: Appearance::Light,
                },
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
        (Event::TurnWorking, "turn.working"),
        (Event::TurnFirstWord { after_ms: 1_300 }, "turn.first_word"),
        (
            Event::ModelsState {
                install: ModelInstall {
                    phase: InstallPhase::Ready,
                    items: Vec::new(),
                    done_bytes: 0,
                    total_bytes: 0,
                    remaining_ms: None,
                    error: None,
                },
            },
            "models.state",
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
        "protectedFolders": [],
        "forbiddenFolders": []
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
fn core_settings_refuse_unknown_fields() {
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value["wakeWord"] = json!("Friday");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_listening_delays() {
    // Decided on 2026-12-05 (JAR-105): 8 s after « Jarvis » alone (§6.1),
    // pause after 1 min without speech (EF-28), 20 s of follow-up.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["idleTimeoutMs"], 8_000);
    assert_eq!(value["autoPauseMs"], 60_000);
    assert_eq!(value["followUpMs"], 20_000);
    assert_eq!(value["voiceOutput"], true);
}

#[test]
fn core_settings_wake_on_the_name_by_default() {
    // JAR-151: « Jarvis » wakes him unless the user turns it off.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["wakeWord"], true);
    let mut value = value;
    value.as_object_mut().unwrap().remove("wakeWord");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_cancel_echo_by_default() {
    // JAR-103: on unless the user turns it off for their hardware.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["echoCancellation"], true);
    let mut value = value;
    value.as_object_mut().unwrap().remove("echoCancellation");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_refuse_a_missing_field() {
    // `settings.update` comes from the webview: a field it left out is an
    // error, never a reset to the default. `config.toml` fills its own gaps.
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value.as_object_mut().unwrap().remove("voiceOutput");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_default_shortcuts_are_the_spec_keys() {
    // EF-01, EF-26, EF-27: Ctrl+Space, Ctrl+Shift+P, Ctrl+Shift+S.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(
        value["shortcuts"],
        json!({
            "wake": "Control+Space",
            "pause": "Control+Shift+KeyP",
            "stop": "Control+Shift+KeyS"
        })
    );
    // Every shortcut is required on the wire, as every other setting.
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value["shortcuts"].as_object_mut().unwrap().remove("stop");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn shortcut_action_names() {
    for action in ShortcutAction::ALL {
        assert_eq!(
            serde_json::to_value(action).unwrap(),
            json!(action.as_str())
        );
        // `Shortcuts` has one field per action, by the same name.
        let shortcuts = serde_json::to_value(Shortcuts::default()).unwrap();
        assert_eq!(
            shortcuts[action.as_str()],
            json!(Shortcuts::default().keys(action))
        );
    }
}

#[test]
fn shortcut_status_shape() {
    let status = ShortcutStatus {
        action: ShortcutAction::Stop,
        keys: "Control+Shift+KeyS".into(),
        state: ShortcutState::Unavailable,
    };
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        json!({ "action": "stop", "keys": "Control+Shift+KeyS", "state": "unavailable" })
    );
}
