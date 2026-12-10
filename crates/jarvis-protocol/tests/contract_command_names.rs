//! The wire name of every command (CDC §6.7): the `type` the core parses and
//! the name an error or a log line gives, which `Command::name()` repeats.
//! One case per variant, so a rename or a `name()` arm that drifts fails here
//! (JAR-275).

use jarvis_protocol::{
    Command, HudScreen, Lang, MemoryId, ModelProfileId, NoticeId, OnboardingStep, PageSize,
    PermissionSettings, PlanId, PluginId, PopupId, SessionId, ShortcutAction, Theme, TurnId,
    UserDecision, ValidationMode, VoiceMode,
};
use serde_json::json;

#[path = "support/wire.rs"]
mod wire;

use wire::type_of;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one case per command: an exhaustive list is the point"
)]
fn commands_use_spec_names() {
    let plugin = || PluginId::new("jarvis.mail");
    let cases = [
        (Command::Status, "status"),
        (Command::ProfileList, "profile.list"),
        (
            Command::ProfileSelect {
                profile: ModelProfileId::new("standard"),
            },
            "profile.select",
        ),
        (
            Command::ProfileAdd {
                path: "/home/me/model.gguf".into(),
            },
            "profile.add",
        ),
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
        (
            Command::HistoryResume {
                session_id: SessionId::new("s1"),
            },
            "history.resume",
        ),
        (
            Command::HistoryDelete {
                session_id: SessionId::new("s1"),
            },
            "history.delete",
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
        (
            Command::PopupClose {
                popup_id: PopupId::new("p1"),
            },
            "popup.close",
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
        (Command::VoiceList, "voice.list"),
        (Command::VoiceTest { lang: Lang::En }, "voice.test"),
        (Command::UpdateCheck, "update.check"),
        (Command::UpdateInstall, "update.install"),
        (Command::HudVisibility { visible: false }, "hud.visibility"),
        (Command::ModelsDownload, "models.download"),
        (Command::ModelsPause, "models.pause"),
        (Command::AutostartGet, "autostart.get"),
        (Command::AutostartSet { enabled: true }, "autostart.set"),
        (Command::OnboardingGet, "onboarding.get"),
        (
            Command::OnboardingGo {
                step: OnboardingStep::Model,
            },
            "onboarding.go",
        ),
        (Command::OnboardingFinish, "onboarding.finish"),
        (Command::OnboardingRestart, "onboarding.restart"),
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
