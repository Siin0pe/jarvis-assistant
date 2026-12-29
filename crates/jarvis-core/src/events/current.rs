//! The state the bus's events carry whole, kept as each one is published:
//! a client that starts, reloads or lags reads it in `status`
//! instead of waiting for the next change. A leaf of the bus: it imports
//! only the protocol.

use std::collections::VecDeque;

use jarvis_protocol::{
    Event, Lang, ModelInstall, Notice, NoticeId, OnboardingState, PopupId, ShortcutStatus, Theme,
    UpcomingItem, UpdateState, VoiceHealth, WeatherReading,
};

/// Open notices kept: [`EVENTS_KEPT`](super::EVENTS_KEPT), the oldest
/// dropped past it, so that notices nobody closes never grow the memory.
const NOTICES_KEPT: usize = super::EVENTS_KEPT;

/// Popups kept open in the state, as for the notices: past it the oldest is
/// forgotten (its `popup.close` then changes nothing), so that popups nobody
/// closes never grow the memory.
///
/// 64: the bound of [`PLUGIN_NOTICES_KEPT`](crate::PLUGIN_NOTICES_KEPT)
/// (ADR-0029).
const POPUPS_KEPT: usize = 64;

/// The last value of each state only events carry. The model's health is
/// not here: the orchestrator keeps it, to refuse a request it cannot run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Current {
    /// `voice.health`; `None` until the voice reports.
    pub(crate) voice: Option<VoiceHealth>,
    /// `theme.changed`; the default (Jarvis, dark) before any.
    pub(crate) theme: Theme,
    /// `settings.changed`; the settings' default (French) before any.
    pub(crate) language: Lang,
    /// `update.state`; `None` until an update service reports.
    pub(crate) update: Option<UpdateState>,
    /// `onboarding.state`; `None` until the core has read where the journey
    /// was left.
    pub(crate) onboarding: Option<OnboardingState>,
    /// `notice` not yet `notice.closed`, oldest first.
    pub(crate) notices: VecDeque<Notice>,
    /// `upcoming.changed`: what comes next.
    pub(crate) upcoming: Option<UpcomingItem>,
    /// `weather.changed`: the latest reading.
    pub(crate) weather: Option<WeatherReading>,
    /// `speech.state`: Jarvis's voice plays.
    pub(crate) speaking: bool,
    /// `models.state`; `None` until the installation has read what is
    /// installed.
    pub(crate) models: Option<ModelInstall>,
    /// `shortcuts.state`; empty until the shell registered them.
    pub(crate) shortcuts: Vec<ShortcutStatus>,
    /// `popup.shown` not yet `popup.closed`, oldest first.
    popups: VecDeque<PopupId>,
}

impl Default for Current {
    fn default() -> Self {
        Self {
            voice: None,
            theme: Theme::default(),
            language: Lang::Fr,
            update: None,
            onboarding: None,
            notices: VecDeque::new(),
            upcoming: None,
            weather: None,
            speaking: false,
            models: None,
            shortcuts: Vec::new(),
            popups: VecDeque::new(),
        }
    }
}

impl Current {
    /// Applies `event`, published now; any other event changes nothing.
    pub(crate) fn apply(&mut self, event: &Event) {
        match event {
            Event::VoiceHealth { health } => self.voice = Some(health.clone()),
            Event::ThemeChanged { theme } => self.theme.clone_from(theme),
            Event::SettingsChanged { settings } => self.language = settings.language,
            Event::UpdateState { state } => self.update = Some(state.clone()),
            Event::OnboardingState { state } => self.onboarding = Some(state.clone()),
            Event::Notice { notice } => {
                if self.notices.len() == NOTICES_KEPT {
                    self.notices.pop_front();
                }
                self.notices.push_back(notice.clone());
            }
            Event::NoticeClosed { id } => self.notices.retain(|notice| &notice.id != id),
            Event::UpcomingChanged { next } => self.upcoming.clone_from(next),
            Event::WeatherChanged { reading } => self.weather.clone_from(reading),
            Event::SpeechState { speaking } => self.speaking = *speaking,
            Event::ModelsState { install } => self.models = Some(install.clone()),
            Event::ShortcutsState { shortcuts } => self.shortcuts.clone_from(shortcuts),
            Event::PopupShown { popup_id, .. } => {
                if self.popups.len() == POPUPS_KEPT {
                    self.popups.pop_front();
                }
                self.popups.push_back(popup_id.clone());
            }
            Event::PopupClosed { popup_id } => self.popups.retain(|open| open != popup_id),
            Event::TurnStarted { .. }
            | Event::TurnDelta { .. }
            | Event::TurnWorking
            | Event::ToolPlan { .. }
            | Event::ToolCall { .. }
            | Event::ToolProgress { .. }
            | Event::ToolResult { .. }
            | Event::PermissionRequest { .. }
            | Event::PermissionDecision { .. }
            | Event::TurnEnded { .. }
            | Event::TurnFirstWord { .. }
            | Event::SpeechSentence { .. }
            | Event::ListenState { .. }
            | Event::ListenWoke { .. }
            | Event::ListenPartial { .. }
            | Event::TelemetryTick { .. }
            | Event::PluginState { .. }
            | Event::ConnectionState { .. }
            | Event::ConnectionRemoved { .. }
            | Event::ModelHealth { .. }
            | Event::ProfileChanged { .. }
            | Event::VoiceLevel { .. }
            | Event::UiShow { .. }
            | Event::VoiceOutput { .. }
            | Event::VoiceMode { .. }
            | Event::ModelsFolderState { .. }
            | Event::SessionChanged { .. } => {}
        }
    }

    /// Whether the popup `id` is open.
    pub(crate) fn has_popup(&self, id: &PopupId) -> bool {
        self.popups.contains(id)
    }

    /// Whether the notice `id` is open.
    pub(crate) fn is_open(&self, id: &NoticeId) -> bool {
        self.notices.iter().any(|notice| &notice.id == id)
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{
        InstallPhase, ModelInstall, NoticeLevel, ShortcutAction, ShortcutState, VoiceHealth,
    };

    use super::{Current, Event, NOTICES_KEPT, Notice, NoticeId, ShortcutStatus, Theme};

    fn notice(id: &str) -> Notice {
        Notice {
            id: NoticeId::new(id),
            plugin_id: None,
            level: NoticeLevel::Info,
            text: id.to_owned(),
            spoken: false,
            actions: Vec::new(),
        }
    }

    #[test]
    fn the_oldest_notice_goes_past_the_limit() {
        let mut current = Current::default();
        for n in 0..=NOTICES_KEPT {
            current.apply(&Event::Notice {
                notice: notice(&n.to_string()),
            });
        }
        assert_eq!(current.notices.len(), NOTICES_KEPT);
        assert!(!current.is_open(&NoticeId::new("0")));
        assert!(current.is_open(&NoticeId::new("1")));
    }

    #[test]
    fn a_closed_notice_is_no_longer_open() {
        let mut current = Current::default();
        current.apply(&Event::Notice {
            notice: notice("a"),
        });
        current.apply(&Event::NoticeClosed {
            id: NoticeId::new("a"),
        });
        assert_eq!(current.notices, []);
    }

    #[test]
    fn applies_every_state_event_it_carries() {
        let mut current = Current::default();
        current.apply(&Event::VoiceHealth {
            health: VoiceHealth::NoDevice,
        });
        assert_eq!(current.voice, Some(VoiceHealth::NoDevice));

        let theme = Theme {
            plugin_id: None,
            appearance: jarvis_protocol::Appearance::Light,
        };
        current.apply(&Event::ThemeChanged {
            theme: theme.clone(),
        });
        assert_eq!(current.theme, theme);
        assert_eq!(
            Current::default().theme,
            Theme::default(),
            "dark until a change"
        );

        current.apply(&Event::UpdateState {
            state: jarvis_protocol::UpdateState::Checking,
        });
        assert_eq!(current.update, Some(jarvis_protocol::UpdateState::Checking));

        let upcoming = jarvis_protocol::UpcomingItem {
            at_ms: jarvis_protocol::Timestamp::new(10),
            title: "Appeler Alex".to_owned(),
        };
        current.apply(&Event::UpcomingChanged {
            next: Some(upcoming.clone()),
        });
        assert_eq!(current.upcoming, Some(upcoming));
        current.apply(&Event::UpcomingChanged { next: None });
        assert_eq!(current.upcoming, None);

        current.apply(&Event::SpeechState { speaking: true });
        assert!(current.speaking);
        current.apply(&Event::SpeechState { speaking: false });
        assert!(!current.speaking);

        let install = ModelInstall::new(InstallPhase::Ready, Vec::new());
        current.apply(&Event::ModelsState {
            install: install.clone(),
        });
        assert_eq!(current.models, Some(install));

        let shortcuts = vec![ShortcutStatus {
            action: ShortcutAction::Wake,
            keys: "Control+Space".to_owned(),
            state: ShortcutState::Active,
        }];
        current.apply(&Event::ShortcutsState {
            shortcuts: shortcuts.clone(),
        });
        assert_eq!(current.shortcuts, shortcuts);
        assert_eq!(
            Current::default().shortcuts,
            [],
            "empty until the shell registered them"
        );
    }

    #[test]
    fn another_event_changes_nothing() {
        let mut current = Current::default();
        let before = current.clone();
        current.apply(&Event::TurnDelta {
            text: "Bonjour".to_owned(),
        });
        current.apply(&Event::VoiceOutput { enabled: false });
        assert_eq!(current, before);
        assert_eq!(current.notices.len(), 0);
        assert!(current.voice.is_none() && current.update.is_none() && current.models.is_none());
    }
}
