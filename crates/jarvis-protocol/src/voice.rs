//! Listening states and voice events (spec §6.1, §6.7).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::TurnId;

/// Whether Jarvis is listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ListenState {
    /// No conversation: only the wake word and the shortcut count (EF-25).
    Idle,
    /// Listening to a request.
    Active,
    /// Conversation kept but not listening; only the wake word and the
    /// shortcut count, and they resume it (EF-26, EF-28).
    Paused,
}

/// How the microphone is used (`voice.set_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum VoiceMode {
    /// Wake word and voice activity.
    Listen,
    /// Microphone off.
    Muted,
    /// Push to talk.
    Ptt,
}

/// Events sent by the voice chain to the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum VoiceEvent {
    /// The wake word was heard.
    #[serde(rename = "voice.wake")]
    Wake,
    /// Final transcript of an utterance.
    #[serde(rename = "voice.final")]
    Final {
        /// The transcript.
        text: String,
    },
    /// The user spoke over Jarvis.
    #[serde(rename = "voice.bargein")]
    BargeIn,
    /// Speech started for a turn.
    #[serde(rename = "tts.started")]
    TtsStarted {
        /// The turn being spoken.
        turn_id: TurnId,
    },
    /// Speech ended for a turn.
    #[serde(rename = "tts.ended")]
    TtsEnded {
        /// The turn that was spoken.
        turn_id: TurnId,
    },
}
