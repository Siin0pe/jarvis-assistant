//! The microphone cut, opened again, then in push to talk.

use super::script::Script;
use crate::event::{Event, EventEnvelope};
use crate::settings::CoreSettings;
use crate::voice::{ListenState, VoiceHealth, VoiceMode};

/// The microphone at rest, cut at 1 s, opened again at 2.5 s, then in push
/// to talk at 4 s, the setting changed with it (ADR-0124).
#[must_use]
pub fn microphone_modes() -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            0,
            Event::VoiceHealth {
                health: VoiceHealth::Ready,
            },
        )
        .after(
            0,
            Event::ListenState {
                state: ListenState::Idle,
            },
        )
        .after(
            0,
            Event::SettingsChanged {
                settings: CoreSettings::default(),
            },
        )
        .after(
            1_000,
            Event::VoiceMode {
                mode: VoiceMode::Muted,
            },
        )
        .after(
            1_500,
            Event::VoiceMode {
                mode: VoiceMode::Listen,
            },
        )
        .after(
            1_500,
            Event::SettingsChanged {
                settings: CoreSettings {
                    revision: 1,
                    push_to_talk: true,
                    ..CoreSettings::default()
                },
            },
        )
        .after(
            0,
            Event::VoiceMode {
                mode: VoiceMode::Ptt,
            },
        )
        .done()
}
