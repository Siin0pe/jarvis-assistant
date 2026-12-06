//! [`ListenTimeouts`]: how long Jarvis listens without the wake word, and
//! how long a conversation lasts without an exchange (§6.1, EF-28, JAR-15).

use std::time::Duration;

use jarvis_protocol::CoreSettings;

/// The listening timers' lengths, from [`CoreSettings`] at start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListenTimeouts {
    /// After « Jarvis » said alone (or the shortcut), how long Jarvis
    /// listens without the wake word for a first word (`idleTimeoutMs`,
    /// 8 s, §6.1).
    pub idle: Duration,
    /// After Jarvis spoke (`tts.ended`), how long it listens without the
    /// wake word (`followUpMs`, 20 s, decided 2026-12-05).
    pub follow_up: Duration,
    /// Without an exchange, a request or an answer, an active conversation
    /// pauses by itself (`autoPauseMs`, 1 min, EF-28).
    pub auto_pause: Duration,
}

impl From<&CoreSettings> for ListenTimeouts {
    fn from(settings: &CoreSettings) -> Self {
        Self {
            idle: Duration::from_millis(settings.idle_timeout_ms.into()),
            follow_up: Duration::from_millis(settings.follow_up_ms.into()),
            auto_pause: Duration::from_millis(settings.auto_pause_ms.into()),
        }
    }
}

impl Default for ListenTimeouts {
    /// The settings' defaults: 8 s, 20 s and 1 min.
    fn default() -> Self {
        Self::from(&CoreSettings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_settings_defaults() {
        assert_eq!(
            ListenTimeouts::default(),
            ListenTimeouts {
                idle: Duration::from_secs(8),
                follow_up: Duration::from_secs(20),
                auto_pause: Duration::from_secs(60),
            }
        );
    }

    #[test]
    fn each_timeout_comes_from_its_own_setting() {
        let settings = CoreSettings {
            idle_timeout_ms: 1,
            follow_up_ms: 2,
            auto_pause_ms: 3,
            ..CoreSettings::default()
        };
        let timeouts = ListenTimeouts::from(&settings);
        assert_eq!(timeouts.idle, Duration::from_millis(1));
        assert_eq!(timeouts.follow_up, Duration::from_millis(2));
        assert_eq!(timeouts.auto_pause, Duration::from_millis(3));
    }
}
