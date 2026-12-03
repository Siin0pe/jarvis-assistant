//! Wire contract with the HUD and the CLI: names and shapes of messages.

use jarvis_protocol::plugin::PluginStatus;
use jarvis_protocol::{
    Command, Event, EventEnvelope, Hello, ListenState, ModelProfileId, PROTOCOL_VERSION,
    PermissionReason, PermissionRequest, PluginId, PluginManifest, ToolCall, ToolCallId,
    ToolResult, TurnId, TurnLatency, TurnStatus, UserDecision, UserInput, VoiceEvent,
    check_version,
};
use serde_json::{Value, json};

fn call() -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        tool: "files.delete".into(),
        arguments: json!({ "path": "a.txt" }),
    }
}

#[allow(clippy::unwrap_used)] // test helper
fn type_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).unwrap()["type"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn events_use_spec_names() {
    let cases = [
        (
            Event::TurnStarted {
                input: UserInput::Text { text: "hi".into() },
            },
            "turn.started",
        ),
        (Event::TurnDelta { text: "h".into() }, "turn.delta"),
        (Event::ToolCall { call: call() }, "tool.call"),
        (
            Event::ToolResult {
                result: ToolResult {
                    call_id: ToolCallId::new("c1"),
                    content: "ok".into(),
                    is_error: false,
                },
            },
            "tool.result",
        ),
        (
            Event::PermissionRequest {
                request: PermissionRequest {
                    call: call(),
                    reason: PermissionReason::DeleteFile,
                },
            },
            "permission.request",
        ),
        (
            Event::PermissionDecision {
                call_id: ToolCallId::new("c1"),
                decision: UserDecision::AllowOnce,
            },
            "permission.decision",
        ),
        (
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: TurnLatency::default(),
            },
            "turn.ended",
        ),
        (
            Event::TelemetryTick {
                cpu_percent: 1.0,
                ram_used_mib: 2,
                vram_used_mib: None,
            },
            "telemetry.tick",
        ),
        (
            Event::PluginState {
                plugin_id: PluginId::new("jarvis.files"),
                status: PluginStatus::Running,
            },
            "plugin.state",
        ),
        (
            Event::ProfileChanged {
                profile_id: ModelProfileId::new("light"),
            },
            "profile.changed",
        ),
        (
            Event::ListenState {
                state: ListenState::Paused,
            },
            "listen.state",
        ),
    ];
    for (event, name) in cases {
        assert_eq!(type_of(&event), name);
    }
}

#[test]
fn voice_events_use_spec_names() {
    let turn = TurnId::new("t1");
    let cases = [
        (VoiceEvent::Wake, "voice.wake"),
        (
            VoiceEvent::Final {
                text: "bonjour".into(),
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
    ];
    for (event, name) in cases {
        assert_eq!(type_of(&event), name);
    }
}

#[test]
fn commands_use_spec_names() {
    let cases = [
        (
            Command::TurnSubmit {
                input: UserInput::Voice { text: "hi".into() },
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
                call_id: ToolCallId::new("c1"),
                decision: UserDecision::Deny,
            },
            "permission.decide",
        ),
        (
            Command::ProfileSelect {
                profile_id: ModelProfileId::new("standard"),
            },
            "profile.select",
        ),
        (
            Command::PluginEnable {
                plugin_id: PluginId::new("jarvis.mail"),
            },
            "plugin.enable",
        ),
        (
            Command::PluginDisable {
                plugin_id: PluginId::new("jarvis.mail"),
            },
            "plugin.disable",
        ),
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
            call_id: ToolCallId::new("c1"),
            decision: UserDecision::AlwaysAllow,
        },
    };
    let value = serde_json::to_value(&envelope).unwrap();
    assert_eq!(
        value,
        json!({
            "seq": 3,
            "tsMs": 1200,
            "turnId": "t1",
            "event": { "type": "permission.decision", "callId": "c1", "decision": "always_allow" }
        })
    );
    let back: EventEnvelope = serde_json::from_value(value).unwrap();
    assert_eq!(back, envelope);
}

#[test]
fn command_from_the_hud_parses() {
    let raw = json!({ "type": "turn.submit", "input": { "source": "text", "text": "ouvre Word" } });
    let command: Command = serde_json::from_value(raw).unwrap();
    assert_eq!(
        command,
        Command::TurnSubmit {
            input: UserInput::Text {
                text: "ouvre Word".into()
            }
        }
    );
}

#[test]
fn malformed_command_is_refused() {
    let raw = json!({ "type": "turn.interrupt", "turn_id": "t1" });
    assert!(serde_json::from_value::<Command>(raw).is_err());
}

#[test]
fn version_check() {
    assert!(check_version(Hello::default()).is_ok());
    let old: Value = json!({ "protocolVersion": PROTOCOL_VERSION + 1 });
    assert!(check_version(serde_json::from_value(old).unwrap()).is_err());
}

const MANIFEST: &str = r#"
id = "jarvis.files"
name = "Fichiers"
version = "0.1.0"
tools = ["files.read", "files.delete"]
capabilities = ["files", "screen"]

[engine]
command = "jarvis-files.exe"
skills = ["skills/files.md"]

[[widgets]]
slot = "panel.left"
element = "jarvis-files-recent"
entry = "widgets/recent.js"
events = ["tool.result"]
"#;

#[test]
fn manifest_parses() {
    let manifest = PluginManifest::from_toml(MANIFEST).unwrap();
    assert_eq!(manifest.id, PluginId::new("jarvis.files"));
    assert_eq!(manifest.widgets.len(), 1);
    assert_eq!(manifest.engine.unwrap().command, "jarvis-files.exe");
}

#[test]
fn manifest_with_unknown_field_is_refused() {
    let typo = MANIFEST.replace("capabilities", "capabilites");
    assert!(PluginManifest::from_toml(&typo).is_err());
    let nested = MANIFEST.replace("skills =", "skill =");
    assert!(PluginManifest::from_toml(&nested).is_err());
}
