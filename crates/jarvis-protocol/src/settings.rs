//! Settings of Jarvis itself (spec §6.5 settings screen, EF-28).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::shortcut::Shortcuts;
use crate::voice::Lang;

/// Hours during which nothing is said aloud: notices are only shown. Minutes since midnight, local time; `start > end` spans midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct QuietHours {
    /// Start, 0 to 1439.
    pub start_min: u16,
    /// End, 0 to 1439.
    pub end_min: u16,
}

/// Settings of Jarvis itself, in `config.toml` (`settings.get`,
/// `settings.update`). Plugins have their own (`plugin.settings`).
///
/// Every field is required on the wire: `settings.update` never resets a
/// setting it left out. `config.toml` fills its missing keys with the
/// defaults when it is read (`jarvis-storage`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent on/off settings, one switch each on the settings screen"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CoreSettings {
    /// Version of the settings; `settings.update` is refused with
    /// `conflict` when it is not the current one.
    pub revision: u32,
    /// Language of the answers to typed requests; a spoken request is
    /// answered in the language it was said in (EF-03).
    pub language: Lang,
    /// Silence after « Jarvis » said alone before listening goes back to
    /// rest (§6.1), 8 000 by default.
    pub idle_timeout_ms: u32,
    /// Silence before an active conversation pauses by itself (EF-28),
    /// 60 000 by default.
    pub auto_pause_ms: u32,
    /// After Jarvis spoke (an answer, "Je continue ?", a reminder), how long
    /// it keeps listening without the wake word, 20 000 by default.
    pub follow_up_ms: u32,
    /// Wake word sensitivity, 0 to 100 (§6.1); 50 by default, a score of
    /// 0.995 with the user's verifier and 0.98 without (`jarvis-voice`'s
    /// `WakeSensitivity`, a logarithmic scale, JAR-130).
    pub wake_threshold: u8,
    /// Microphone, by `AudioDevice::id`; `None` follows the system default.
    pub input_device: Option<String>,
    /// Voice by language: the id of a voice model of `models.lock`
    /// (ADR-0035). A missing one uses the language's first voice there; a
    /// language with no voice is not spoken.
    pub voices: BTreeMap<Lang, String>,
    /// Jarvis speaks its answers (`voice.output`, EF-14); when off they are
    /// only shown, `true` by default. Read at start; each `voice.output`
    /// records it.
    pub voice_output: bool,
    /// Echo cancellation (JAR-103): Jarvis removes its own voice from the
    /// microphone while it speaks, `true` by default. Off for hardware it
    /// does not suit, such as a headset or a device that cancels echo
    /// itself. Read by the listening thread, which runs the canceller
    /// (JAR-111).
    pub echo_cancellation: bool,
    /// Thinking mode of the model (§6.2): slower, better on hard requests.
    pub thinking: bool,
    /// When nothing is said aloud.
    pub quiet_hours: Option<QuietHours>,
    /// Check for updates every 6 hours (§6.8).
    pub auto_update_check: bool,
    /// Fewer animations in the HUD (ENF-07); the system setting also counts.
    pub reduced_motion: bool,
    /// The keys of the global shortcuts (JAR-109). Read at start; only
    /// `shortcut.set` changes them, once the system accepts the keys, so
    /// `settings.update` must leave them as they are.
    pub shortcuts: Shortcuts,
}

impl Default for CoreSettings {
    fn default() -> Self {
        Self {
            revision: 0,
            language: Lang::Fr,
            idle_timeout_ms: 8_000,
            auto_pause_ms: 60_000,
            follow_up_ms: 20_000,
            wake_threshold: 50,
            input_device: None,
            voices: BTreeMap::new(),
            voice_output: true,
            echo_cancellation: true,
            thinking: false,
            quiet_hours: None,
            auto_update_check: true,
            reduced_motion: false,
            shortcuts: Shortcuts::default(),
        }
    }
}

/// A microphone (`audio.devices`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AudioDevice {
    /// Stable identifier, for `CoreSettings::input_device`.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
    /// The system default.
    pub is_default: bool,
}
