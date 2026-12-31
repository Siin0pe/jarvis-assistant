//! The wire name of every command (CDC §6.7): the `type` the core parses and
//! the name an error or a log line gives, which `Command::name()` repeats.
//! One case per variant, so a rename or a `name()` arm that drifts fails here.

use jarvis_protocol::{
    AccountId, Command, ConnectionArgument, ConnectionCommand, ConnectionEnvName,
    ConnectionEnvValue, ConnectionEnvVariable, ConnectionId, ConnectionText, ConnectionUrl,
    HudScreen, JarvisFolder, Lang, MemoryId, ModelProfileId, NoticeId, OnboardingStep, PageSize,
    PermissionSettings, PlanId, PluginId, SessionId, ShortcutAction, Theme, TurnId, UserDecision,
};
use serde_json::json;

use crate::support::wire::type_of;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one case per command: an exhaustive list is the point"
)]
fn commands_use_spec_names() {
    let plugin = || PluginId::new("jarvis.mail");
    let connection = || ConnectionId::new("c1");
    let url = || ConnectionUrl::parse("https://mcp.example.com/mcp").unwrap();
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
        (Command::VoiceMute { muted: true }, "voice.mute"),
        (Command::VoicePtt { pressed: true }, "voice.ptt"),
        (Command::typed("hi".into()), "turn.submit"),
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
        (
            Command::MemoryUpdate {
                id: MemoryId::new("m1"),
                content: "mets du jazz".into(),
            },
            "memory.update",
        ),
        (Command::SpeechStop, "speech.stop"),
        (Command::ConversationSuspend, "conversation.suspend"),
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
        (Command::ConnectionList, "connection.list"),
        (Command::ConnectionCatalogue, "connection.catalogue"),
        (
            Command::ConnectionSearch {
                service: ConnectionText::new("Notion").unwrap(),
            },
            "connection.search",
        ),
        (Command::ConnectionSearchCancel, "connection.search_cancel"),
        (
            Command::ConnectionInspect { url: url() },
            "connection.inspect",
        ),
        (
            Command::ConnectionAdd {
                name: ConnectionText::new("Agenda").unwrap(),
                url: url(),
                publisher: None,
            },
            "connection.add",
        ),
        (
            Command::ConnectionAddLocal {
                name: ConnectionText::new("Notes").unwrap(),
                command: ConnectionCommand::new("npx").unwrap(),
                args: vec![ConnectionArgument::new("-y").unwrap()],
                env: vec![ConnectionEnvVariable {
                    name: ConnectionEnvName::new("NOTES_KEY").unwrap(),
                    value: ConnectionEnvValue::new("secret").unwrap(),
                }],
            },
            "connection.add_local",
        ),
        (
            Command::ConnectionConnect {
                connection_id: connection(),
            },
            "connection.connect",
        ),
        (
            Command::ConnectionDisconnect {
                connection_id: connection(),
            },
            "connection.disconnect",
        ),
        (
            Command::ConnectionRemove {
                connection_id: connection(),
            },
            "connection.remove",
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
                    rules: vec![],
                    protected_folders: vec![r"C:\Windows".into()],
                    forbidden_folders: Vec::new(),
                    folder_deletion: false,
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
        (Command::VoiceList, "voice.list"),
        (Command::VoiceTest { lang: Lang::En }, "voice.test"),
        (Command::UpdateCheck, "update.check"),
        (Command::UpdateInstall, "update.install"),
        (Command::HudVisibility { visible: false }, "hud.visibility"),
        (Command::ModelsDownload, "models.download"),
        (Command::ModelsPause, "models.pause"),
        (
            Command::ModelsFolderCheck { folder: None },
            "modelsFolder.check",
        ),
        (
            Command::ModelsFolderMove {
                folder: Some("/models".into()),
            },
            "modelsFolder.move",
        ),
        (Command::ModelsFolderCancel, "modelsFolder.cancel"),
        (Command::AutostartGet, "autostart.get"),
        (Command::AutostartSet { enabled: true }, "autostart.set"),
        (Command::DisplayScreens, "display.screens"),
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
            Command::OnboardingModelsFolder {
                folder: "/mnt/data/Jarvis/models".into(),
            },
            "onboarding.models_folder",
        ),
        (
            Command::FolderOpen {
                folder: JarvisFolder::Logs,
            },
            "folder.open",
        ),
        (
            Command::HudShow {
                screen: HudScreen::Fullscreen,
                page: None,
            },
            "hud.show",
        ),
        (Command::AccountList, "account.list"),
        (
            Command::AccountLink {
                plugin_id: plugin(),
                account_id: AccountId::new("calendar"),
            },
            "account.link",
        ),
        (
            Command::AccountUnlink {
                plugin_id: plugin(),
                account_id: AccountId::new("calendar"),
            },
            "account.unlink",
        ),
    ];
    let mut covered = [false; COMMANDS];
    for (command, name) in cases {
        assert_eq!(type_of(&command), name);
        // The name an error gives is the one on the wire.
        assert_eq!(command.name(), name);
        covered[variant(&command)] = true;
    }
    let missing: Vec<usize> = (0..COMMANDS).filter(|&index| !covered[index]).collect();
    assert!(missing.is_empty(), "commands without a case: {missing:?}");
}

/// Which command `command` is, as a number: a `match` with no wildcard, so a
/// command added to the protocol does not compile here until it is listed,
/// and `every_command_has_a_case` then fails until it has a case above
/// (the names are written in serde, in `name()` and here, and only this
/// test ties all three for every command).
const fn variant(command: &Command) -> usize {
    match command {
        Command::Status => 0,
        Command::TurnSubmit { .. } => 1,
        Command::TurnInterrupt { .. } => 2,
        Command::PermissionDecide { .. } => 3,
        Command::ProfileList => 4,
        Command::ProfileSelect { .. } => 5,
        Command::ProfileAdd { .. } => 6,
        Command::PluginList => 7,
        Command::PluginEnable { .. } => 8,
        Command::PluginDisable { .. } => 9,
        Command::ListenWake => 10,
        Command::ListenPause => 11,
        Command::ListenStop => 12,
        Command::MemoryList { .. } => 13,
        Command::MemoryForget { .. } => 14,
        Command::MemoryClear => 15,
        Command::VoiceMute { .. } => 16,
        Command::VoicePtt { .. } => 17,
        Command::ToolRun { .. } => 18,
        Command::PluginSettings { .. } => 19,
        Command::PluginConfigure { .. } => 20,
        Command::ThemeSelect { .. } => 21,
        Command::NoticeDismiss { .. } => 22,
        Command::SettingsGet => 23,
        Command::SettingsUpdate { .. } => 25,
        Command::AudioDevices => 26,
        Command::VoiceList => 27,
        Command::VoiceTest { .. } => 28,
        Command::UpdateCheck => 29,
        Command::UpdateInstall => 30,
        Command::HudVisibility { .. } => 31,
        Command::HudShow { .. } => 32,
        Command::SpeechStop => 33,
        Command::VoiceOutput { .. } => 34,
        Command::HistoryList { .. } => 35,
        Command::HistoryGet { .. } => 36,
        Command::HistoryResume { .. } => 37,
        Command::HistoryDelete { .. } => 38,
        Command::PermissionSettings => 39,
        Command::PermissionUpdate { .. } => 40,
        Command::ShortcutList => 41,
        Command::ShortcutSet { .. } => 42,
        Command::ModelsDownload => 43,
        Command::ModelsPause => 44,
        Command::AutostartGet => 45,
        Command::AutostartSet { .. } => 46,
        Command::OnboardingGet => 47,
        Command::OnboardingGo { .. } => 48,
        Command::OnboardingFinish => 49,
        Command::OnboardingRestart => 50,
        Command::FolderOpen { .. } => 51,
        Command::ConnectionList => 52,
        Command::ConnectionInspect { .. } => 53,
        Command::ConnectionAdd { .. } => 54,
        Command::ConnectionConnect { .. } => 55,
        Command::ConnectionDisconnect { .. } => 56,
        Command::ConnectionRemove { .. } => 57,
        Command::ConnectionCatalogue => 58,
        Command::OnboardingModelsFolder { .. } => 59,
        Command::ModelsFolderCheck { .. } => 60,
        Command::ModelsFolderMove { .. } => 61,
        Command::ModelsFolderCancel => 62,
        Command::ConnectionSearch { .. } => 63,
        Command::ConnectionSearchCancel => 64,
        Command::MemoryUpdate { .. } => 65,
        Command::ConversationSuspend => 66,
        Command::DisplayScreens => 67,
        Command::ConnectionAddLocal { .. } => 24,
        Command::AccountList => 68,
        Command::AccountLink { .. } => 69,
        Command::AccountUnlink { .. } => 70,
    }
}

/// How many commands [`variant`] numbers.
const COMMANDS: usize = 71;
