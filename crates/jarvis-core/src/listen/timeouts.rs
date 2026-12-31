//! [`ListenTimeouts`]: how long Jarvis listens without the wake word, how
//! long he stays awake without an exchange, and how long a conversation
//! lasts without one (§6.1, EF-28, ADR-0083).

use std::time::Duration;

use jarvis_protocol::CoreSettings;

/// The listening timers' lengths, from [`CoreSettings`] at start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListenTimeouts {
    /// After a wake by the shortcut or on screen, how long Jarvis listens
    /// without the wake word for a first word (`idleTimeoutMs`, 8 s,
    /// §6.1). A wake by « Jarvis » comes with its request (ADR-0197).
    pub idle: Duration,
    /// After Jarvis spoke (`tts.ended`), how long it listens without the
    /// wake word (`followUpMs`, 20 s).
    pub follow_up: Duration,
    /// Without an exchange, a request or an answer, Jarvis goes back to
    /// rest, the conversation kept (`autoPauseMs`, 1 min, EF-28).
    pub auto_pause: Duration,
    /// Without an exchange, the conversation closes as `listen.stop`
    /// closes it, and the next wake opens a new one ([`SESSION_END`]).
    pub session_end: Duration,
}

/// How long a conversation lasts without an exchange: 5 min (ADR-0083,
/// `docs/rules/numbers.md`). Not a setting of the screen.
pub const SESSION_END: Duration = Duration::from_mins(5);

impl From<&CoreSettings> for ListenTimeouts {
    fn from(settings: &CoreSettings) -> Self {
        Self {
            idle: settings.idle_timeout_ms.duration(),
            follow_up: settings.follow_up_ms.duration(),
            auto_pause: settings.auto_pause_ms.duration(),
            session_end: SESSION_END,
        }
    }
}

impl Default for ListenTimeouts {
    /// The settings' defaults: 8 s, 20 s, 1 min and 5 min.
    fn default() -> Self {
        Self::from(&CoreSettings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreSettings, Duration, ListenTimeouts, SESSION_END};

    #[test]
    fn the_defaults_are_the_settings_defaults() {
        assert_eq!(
            ListenTimeouts::default(),
            ListenTimeouts {
                idle: Duration::from_secs(8),
                follow_up: Duration::from_secs(20),
                auto_pause: Duration::from_secs(60),
                session_end: Duration::from_secs(300),
            }
        );
    }

    #[test]
    fn each_timeout_comes_from_its_own_setting() {
        let settings = CoreSettings {
            idle_timeout_ms: jarvis_protocol::Millis::new(1),
            follow_up_ms: jarvis_protocol::Millis::new(2),
            auto_pause_ms: jarvis_protocol::Millis::new(3),
            ..CoreSettings::default()
        };
        let timeouts = ListenTimeouts::from(&settings);
        assert_eq!(timeouts.idle, Duration::from_millis(1));
        assert_eq!(timeouts.follow_up, Duration::from_millis(2));
        assert_eq!(timeouts.auto_pause, Duration::from_millis(3));
        assert_eq!(timeouts.session_end, SESSION_END);
    }
}
