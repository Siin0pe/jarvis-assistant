//! Listening states and voice events (spec §6.1, §6.7).

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::TurnId;

/// Whether Jarvis is listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName)]
#[serde(rename_all = "snake_case")]
#[wire_name(get = "as_str")]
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

/// What woke Jarvis up (EF-01), told by `listen.woke`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WakeSource {
    /// The wake word « Jarvis » (`voice.wake`).
    WakeWord,
    /// The activation shortcut, or `listen.wake` from the HUD or a widget.
    Shortcut,
}

/// How the microphone is used (`voice.mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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

/// Language of a request or an answer (EF-03).
///
/// `ALL` is the single list of languages the HUD reads, in the order it offers
/// them (ADR-0175).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, WireName,
)]
#[serde(rename_all = "snake_case")]
#[wire_name(get = "code", from = "from_code", all = "ALL")]
#[ts(export)]
pub enum Lang {
    /// French.
    Fr,
    /// English.
    En,
}

/// The speech recognition model the user chooses (« Modèle de
/// reconnaissance », ADR-0100). Nemotron 3.5 ASR Streaming always follows
/// the microphone: it ends each utterance, hears « Jarvis » and lets the
/// user cut Jarvis. The medium and heavy models add a second pass: once a
/// request has ended, an offline model transcribes its audio again, more
/// accurately, and its text is the request. The light model is installed
/// with the listening models and transcribes alone while another one
/// downloads; the others are downloaded when chosen.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    TS,
    WireName,
)]
#[serde(rename_all = "snake_case")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum RecognitionModel {
    /// Nemotron alone: no download of its own, the least memory.
    #[default]
    Light,
    /// Canary 180M Flash for the second pass, told the user's language.
    Medium,
    /// Parakeet TDT 0.6B v3 for the second pass: the most accurate, and
    /// the most memory.
    Heavy,
}

impl RecognitionModel {
    /// The `models.lock` id of the model it adds: Nemotron for the light
    /// one, the second pass's model for the others.
    #[must_use]
    pub const fn model_id(self) -> &'static str {
        match self {
            Self::Light => "nemotron-3.5-asr-streaming-1120ms-int8",
            Self::Medium => "canary-180m-flash-int8",
            Self::Heavy => "parakeet-tdt-0.6b-v3-int8",
        }
    }
}

/// A voice of speech synthesis Jarvis knows (`voice.list`): a
/// model of `models.lock` with a `[models.voice]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct VoiceInfo {
    /// Its id: the value of `CoreSettings.voices` that chooses it.
    pub id: String,
    /// The language it reads.
    pub lang: Lang,
    /// The name to show, from the manifest (« Estelle »).
    pub name: String,
    /// Its model is downloaded: a voice that is not cannot be chosen yet.
    pub installed: bool,
}

/// The sentence a voice test says, in the voice's language: the core
/// speaks it with an installed voice (`voice.test`), and the release speaks
/// it with each voice of `models.lock` into the sample the HUD plays while
/// that voice is not downloaded (`jarvis-bench samples`).
#[must_use]
pub const fn voice_sample(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Bonjour, je suis Jarvis. Voici ma voix.",
        Lang::En => "Hello, I'm Jarvis. This is my voice.",
    }
}

/// State of the voice chain (ENF-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum VoiceHealth {
    /// Microphone and speech synthesis work.
    Ready,
    /// No microphone: typed requests still work.
    NoDevice,
    /// The voice service failed; the core restarts it without losing the
    /// session.
    Failed {
        /// What went wrong.
        reason: String,
    },
}

/// Sound levels for the orb's spectrum, the latest value only
/// (`VoiceLink::levels`): levels are continuous, so a stalled reader never
/// queues them up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceLevels {
    /// Microphone, 0 to 100.
    pub input: u8,
    /// Jarvis's voice, 0 to 100.
    pub output: u8,
}

/// Events sent by the voice chain to the core.
///
/// The voice chain never changes the listening state by itself: the core
/// owns every state and timer (8 s of silence, follow-up window) and calls
/// `VoiceLink::set_listen_state`. The voice chain reports what it hears.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum VoiceEvent {
    /// Voice activity started while listening: inside a listening window,
    /// the core hears the utterance's transcript however late it comes.
    #[serde(rename = "voice.speech_start")]
    SpeechStart,
    /// The wake word was heard.
    #[serde(rename = "voice.wake")]
    Wake,
    /// Partial transcript of the utterance under way, sent while its text
    /// changes and before its `voice.final`. Never logged.
    #[serde(rename = "voice.partial")]
    Partial {
        /// The text heard so far.
        text: String,
    },
    /// Final transcript of an utterance.
    #[serde(rename = "voice.final")]
    Final {
        /// The transcript.
        text: String,
        /// The language it was said in.
        lang: Lang,
        /// Start of its first speech, in milliseconds since the Unix epoch:
        /// a « oui » begun before a card asked is not for it (ADR-0157), and
        /// speech begun before any answer may go on with the last request
        /// (ADR-0133).
        /// `None` when it opened on Jarvis's own voice: when the user began
        /// is not known.
        speech_start_ms: Option<crate::Timestamp>,
        /// End of speech, in milliseconds since the Unix epoch: the start of
        /// the latency measures (ENF-01).
        speech_end_ms: crate::Timestamp,
    },
    /// The user spoke over Jarvis.
    #[serde(rename = "voice.bargein")]
    BargeIn,
    /// Jarvis silent, the utterance under way opens on a stop while a turn
    /// runs: the core ends that turn without waiting for `voice.final`.
    /// Sent once per utterance.
    #[serde(rename = "voice.stop_heard")]
    StopHeard {
        /// The turn that ran when the utterance started.
        turn_id: TurnId,
        /// Start of its speech, in milliseconds since the Unix epoch: a
        /// stop begun before the turn is not for it.
        speech_start_ms: crate::Timestamp,
    },
    /// The release of the push-to-talk key was applied
    /// (`VoiceLink::push_to_talk`): the transcript of the utterance it
    /// ended, if any, was sent before, and nothing more comes of it.
    #[serde(rename = "voice.released")]
    Released {
        /// The number of the press, as the core gave it.
        press: u32,
    },
    /// Speech started for a turn.
    #[serde(rename = "tts.started")]
    TtsStarted {
        /// The turn being spoken.
        turn_id: TurnId,
    },
    /// A sentence of a turn starts to sound: its first sample goes to the
    /// output. Sent for each sentence heard, after the turn's `tts.started`;
    /// a sentence that makes no sound sends none.
    #[serde(rename = "tts.sentence")]
    TtsSentence {
        /// The turn being spoken.
        turn_id: TurnId,
        /// Which of the turn's sentences, in the order the voice took them
        /// (`VoiceLink::speak`), from 0.
        index: u32,
    },
    /// Speech ended for a turn.
    #[serde(rename = "tts.ended")]
    TtsEnded {
        /// The turn that was spoken.
        turn_id: TurnId,
    },
    /// A turn ended without making any sound: stopped before its first sample,
    /// failed on every sentence, or had nothing speakable. A turn that already
    /// sounded and was replaced by another turn before its `end_turn` arrived
    /// may also receive `tts.silent`, which is harmless because releasing the
    /// answer text is idempotent.
    #[serde(rename = "tts.silent")]
    TtsSilent {
        /// The turn that ended without sound.
        turn_id: TurnId,
    },
    /// The chain's state changed: microphone unplugged, service restarted.
    #[serde(rename = "voice.health")]
    Health {
        /// The new state.
        health: VoiceHealth,
    },
}

#[cfg(test)]
mod tests {
    use super::{Lang, ListenState, VoiceEvent, VoiceHealth, VoiceLevels};

    #[test]
    fn a_language_code_and_a_listen_state_name_are_what_serde_writes() {
        for lang in Lang::ALL {
            assert_eq!(serde_json::to_value(lang).unwrap(), lang.code());
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("de"), None);
        assert_eq!(Lang::from_code("FR"), None);
        for state in [ListenState::Idle, ListenState::Active, ListenState::Paused] {
            assert_eq!(serde_json::to_value(state).unwrap(), state.as_str());
        }
    }

    #[test]
    fn a_final_transcript_carries_its_language_and_times() {
        let event = VoiceEvent::Final {
            text: "bonjour".into(),
            lang: Lang::En,
            speech_start_ms: Some(crate::Timestamp::new(1_796_302_799_000)),
            speech_end_ms: crate::Timestamp::new(1_796_302_800_000),
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({
                "type": "voice.final",
                "text": "bonjour",
                "lang": "en",
                "speechStartMs": 1_796_302_799_000u64,
                "speechEndMs": 1_796_302_800_000u64,
            })
        );
    }

    #[test]
    fn a_failed_health_carries_its_reason() {
        let health = VoiceHealth::Failed {
            reason: "no microphone".into(),
        };
        assert_eq!(
            serde_json::to_value(&health).unwrap(),
            serde_json::json!({ "state": "failed", "reason": "no microphone" })
        );
    }

    #[test]
    fn sound_levels_are_two_percentages() {
        let levels = VoiceLevels {
            input: 12,
            output: 90,
        };
        assert_eq!(
            serde_json::to_value(levels).unwrap(),
            serde_json::json!({ "input": 12, "output": 90 })
        );
    }
}
