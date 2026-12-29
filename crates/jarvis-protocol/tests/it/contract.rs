//! Wire contract with the HUD and the CLI (CDC §6.7): events, the envelope,
//! the pipe frames and the version check. Commands are in
//! `contract_commands.rs`, settings and permission rules in
//! `contract_settings.rs`.

use jarvis_protocol::ToolOutcome;
use jarvis_protocol::{
    AlwaysOffer, Command, CommandOutcome, ConnectionId, ConnectionState, EVENT_TYPES, Event,
    EventEnvelope, Exchange, Hello, InstallPhase, LatencyStats, ListenState, LookMode, LookRect,
    ModelHealth, ModelInstall, ModelProfile, ModelProfileId, ModelsFolderInfo, ModelsFolderMove,
    ModelsFolderState, PROTOCOL_VERSION, PermissionReason, PermissionRequest, PipeFrame, PlanId,
    PlannedCall, PluginId, PluginState, PopupId, PopupSurface, PrivacyNote, ProfileOrigin,
    ScreenLookPopup, ToolCall, ToolCallId, ToolContent, ToolPlan, ToolResult, TurnId, TurnStatus,
    UpcomingItem, UserDecision, UserInput, VoiceEvent, check_version,
};
use jarvis_protocol::{
    Appearance, CoreSettings, HudView, Lang, Notice, NoticeId, NoticeLevel, OnboardingState,
    OnboardingStep, ShortcutAction, ShortcutState, ShortcutStatus, Theme, Undo, UpdateState,
    VoiceHealth, VoiceMode, WakeSource,
};
use serde_json::json;

use crate::support::wire::type_of;

fn call() -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.delete".into(),
        arguments: json!({ "path": "a.txt" }),
        decision: None,
        summary: Some("Supprimer a.txt".into()),
        label: None,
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
        always: AlwaysOffer::Tool,
        connection: None,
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
                input: UserInput::Text {
                    attachments: None,
                    text: "hi".into(),
                },
                lang: Lang::Fr,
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
                    outcome: ToolOutcome::Done,
                    undo: Some(Undo {
                        tool: "files.restore".into(),
                        arguments: json!({ "path": "a.txt" }),
                        label: "Restaurer a.txt".into(),
                    }),
                    receipt: Some("Supprimé : a.txt".into()),
                    awaits: None,
                    answer: None,
                    names: None,
                },
                duration_ms: Some(jarvis_protocol::Millis::new(1_200)),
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
            Event::ListenPartial {
                text: "bonjour".into(),
            },
            "listen.partial",
        ),
        (
            Event::TelemetryTick {
                vram_used_mib: Some(jarvis_protocol::Mib::new(14_000)),
                vram_total_mib: Some(jarvis_protocol::Mib::new(24_576)),
                gpu_percent: None,
                gpu_name: None,
                cpu_percent: Some(12.5),
                tokens_per_second: Some(31.5),
                last_first_token_ms: Some(jarvis_protocol::Millis::new(420)),
                last_first_word_ms: Some(jarvis_protocol::Millis::new(1_200)),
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
            Event::ConnectionState {
                connection_id: ConnectionId::new("c1"),
                state: ConnectionState::Authorizing,
            },
            "connection.state",
        ),
        (
            Event::ConnectionRemoved {
                connection_id: ConnectionId::new("c1"),
            },
            "connection.removed",
        ),
        (
            Event::ProfileChanged {
                profile: ModelProfileId::new("light"),
            },
            "profile.changed",
        ),
        (Event::SpeechState { speaking: true }, "speech.state"),
        (Event::SpeechSentence { end: Some(42) }, "speech.sentence"),
        (
            Event::ModelHealth {
                health: ModelHealth::Starting,
            },
            "model.health",
        ),
        (Event::VoiceOutput { enabled: false }, "voice.output"),
        (
            Event::VoiceMode {
                mode: VoiceMode::Muted,
            },
            "voice.mode",
        ),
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
                    text: "La fonction Mail a été coupée après trois arrêts.".into(),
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
            Event::UpcomingChanged {
                next: Some(UpcomingItem {
                    at_ms: jarvis_protocol::Timestamp::new(1_796_636_000_000),
                    title: "Appeler Alex".into(),
                }),
            },
            "upcoming.changed",
        ),
        (
            Event::SessionChanged {
                exchanges: vec![Exchange {
                    turn_id: TurnId::new("t1"),
                    request: Some("Quelle heure est-il ?".into()),
                    answer: "Il est 9 h 30.".into(),
                    lang: Lang::Fr,
                }],
            },
            "session.changed",
        ),
        (
            Event::PopupShown {
                popup_id: PopupId::new("p1"),
                plugin_id: PluginId::new("jarvis.screen"),
                surface: PopupSurface::ScreenLook(ScreenLookPopup {
                    mode: LookMode::Screen,
                    area: LookRect {
                        x: 0,
                        y: 0,
                        width: 1440,
                        height: 900,
                    },
                    exchange: None,
                }),
                privacy: PrivacyNote::AnalyzedLocallyNotSaved,
            },
            "popup.shown",
        ),
        (
            Event::PopupClosed {
                popup_id: PopupId::new("p1"),
            },
            "popup.closed",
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
            Event::OnboardingState {
                state: OnboardingState {
                    steps: OnboardingStep::ALL.to_vec(),
                    step: OnboardingStep::Welcome,
                    open: true,
                    relaunched: false,
                    machine: None,
                    models: Vec::new(),
                    profile_chosen: false,
                    models_folder: None,
                },
            },
            "onboarding.state",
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
        (
            Event::TurnFirstWord {
                after_ms: jarvis_protocol::Millis::new(1_300),
            },
            "turn.first_word",
        ),
        (
            Event::ModelsState {
                install: ModelInstall {
                    phase: InstallPhase::Ready,
                    items: Vec::new(),
                    done_bytes: jarvis_protocol::Bytes::new(0),
                    total_bytes: jarvis_protocol::Bytes::new(0),
                    remaining_ms: None,
                    error: None,
                },
            },
            "models.state",
        ),
        (
            Event::ModelsFolderState {
                state: ModelsFolderState {
                    folder: ModelsFolderInfo {
                        folder: "/models/Jarvis/models".into(),
                        size_bytes: jarvis_protocol::Bytes::new(4_000),
                        free_bytes: Some(jarvis_protocol::Bytes::new(10_000)),
                        present: true,
                        is_default: true,
                    },
                    moving: ModelsFolderMove::Idle,
                },
            },
            "modelsFolder.state",
        ),
        (Event::WeatherChanged { reading: None }, "weather.changed"),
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
    let id = || TurnId::new("t1");
    let cases = [
        (VoiceEvent::Wake, "voice.wake"),
        (
            VoiceEvent::Partial {
                text: "bonjour".into(),
            },
            "voice.partial",
        ),
        (
            VoiceEvent::Final {
                text: "bonjour".into(),
                lang: Lang::Fr,
                speech_start_ms: Some(jarvis_protocol::Timestamp::new(1_796_302_799_000)),
                speech_end_ms: jarvis_protocol::Timestamp::new(1_796_302_800_000),
            },
            "voice.final",
        ),
        (VoiceEvent::BargeIn, "voice.bargein"),
        (
            VoiceEvent::StopHeard {
                turn_id: id(),
                speech_start_ms: jarvis_protocol::Timestamp::new(1_796_302_799_000),
            },
            "voice.stop_heard",
        ),
        (VoiceEvent::Released { press: 1 }, "voice.released"),
        (VoiceEvent::TtsStarted { turn_id: id() }, "tts.started"),
        (
            VoiceEvent::TtsSentence {
                turn_id: id(),
                index: 2,
            },
            "tts.sentence",
        ),
        (VoiceEvent::TtsEnded { turn_id: id() }, "tts.ended"),
        (VoiceEvent::TtsSilent { turn_id: id() }, "tts.silent"),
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
        ts_ms: jarvis_protocol::Millis::new(1200),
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
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    };
    assert_eq!(
        serde_json::to_value(&profile).unwrap(),
        json!({
            "name": "standard",
            "origin": { "kind": "manual" },
            "baseUrl": "http://127.0.0.1:8080",
            "model": "model.gguf",
            "mmproj": null,
            "ctxSize": 32768,
            "local": true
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
