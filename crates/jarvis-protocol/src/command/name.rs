//! The name of a command on the wire, for errors and logs.

use super::Command;

impl Command {
    /// The command's `type` on the wire, as `memory.list`: names a command
    /// in an error or a log line without its arguments, which may hold
    /// what the user typed.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::TurnSubmit { .. } => "turn.submit",
            Self::TurnInterrupt { .. } => "turn.interrupt",
            Self::PermissionDecide { .. } => "permission.decide",
            Self::ProfileList => "profile.list",
            Self::ProfileSelect { .. } => "profile.select",
            Self::ProfileAdd { .. } => "profile.add",
            Self::PluginList => "plugin.list",
            Self::PluginEnable { .. } => "plugin.enable",
            Self::PluginDisable { .. } => "plugin.disable",
            Self::ListenWake => "listen.wake",
            Self::ListenPause => "listen.pause",
            Self::ListenStop => "listen.stop",
            Self::MemoryList { .. } => "memory.list",
            Self::MemoryForget { .. } => "memory.forget",
            Self::MemoryClear => "memory.clear",
            Self::VoiceSetMode { .. } => "voice.set_mode",
            Self::VoicePtt { .. } => "voice.ptt",
            Self::ToolRun { .. } => "tool.run",
            Self::PluginSettings { .. } => "plugin.settings",
            Self::PluginConfigure { .. } => "plugin.configure",
            Self::ThemeSelect { .. } => "theme.select",
            Self::NoticeDismiss { .. } => "notice.dismiss",
            Self::PopupClose { .. } => "popup.close",
            Self::SettingsGet => "settings.get",
            Self::SettingsUpdate { .. } => "settings.update",
            Self::AudioDevices => "audio.devices",
            Self::VoiceList => "voice.list",
            Self::VoiceTest { .. } => "voice.test",
            Self::UpdateCheck => "update.check",
            Self::UpdateInstall => "update.install",
            Self::HudVisibility { .. } => "hud.visibility",
            Self::HudShow { .. } => "hud.show",
            Self::SpeechStop => "speech.stop",
            Self::VoiceOutput { .. } => "voice.output",
            Self::HistoryList { .. } => "history.list",
            Self::HistoryGet { .. } => "history.get",
            Self::HistoryResume { .. } => "history.resume",
            Self::HistoryDelete { .. } => "history.delete",
            Self::PermissionSettings => "permission.settings",
            Self::PermissionUpdate { .. } => "permission.update",
            Self::ShortcutList => "shortcut.list",
            Self::ShortcutSet { .. } => "shortcut.set",
            Self::ModelsDownload => "models.download",
            Self::ModelsPause => "models.pause",
            Self::AutostartGet => "autostart.get",
            Self::AutostartSet { .. } => "autostart.set",
            Self::OnboardingGet => "onboarding.get",
            Self::OnboardingGo { .. } => "onboarding.go",
            Self::OnboardingFinish => "onboarding.finish",
            Self::OnboardingRestart => "onboarding.restart",
        }
    }
}
