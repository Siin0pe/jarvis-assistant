//! Settings of Jarvis itself (spec §6.5 settings screen, EF-28).

use std::collections::BTreeMap;

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::context_size::ContextSize;
use crate::display::DisplaySettings;
use crate::gpu::GraphicsChoice;
use crate::screen_reading::ScreenReading;
use crate::shortcut::Shortcuts;
use crate::update::UpdateChannel;
use crate::voice::{Lang, RecognitionModel};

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

/// Where the full screen's bar of functions sits, one icon per function
/// with a window: down the left side, across the top, or down the right
/// side.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName,
)]
#[serde(rename_all = "camelCase")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum FunctionBar {
    /// Down the left side, the default.
    #[default]
    Left,
    /// Across the top, between the header's corners.
    Top,
    /// Down the right side.
    Right,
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
    /// Silence after a wake by the shortcut or on screen before listening
    /// goes back to rest (§6.1), 8 000 by default. A wake by "Jarvis"
    /// comes with its request (ADR-0245).
    pub idle_timeout_ms: crate::Millis,
    /// Silence before an active conversation pauses by itself (EF-28),
    /// 60 000 by default.
    pub auto_pause_ms: crate::Millis,
    /// After Jarvis spoke (an answer, "Je continue ?", a reminder), how long
    /// it keeps listening without the wake word, 20 000 by default.
    pub follow_up_ms: crate::Millis,
    /// Saying "Jarvis" wakes Jarvis, `true` by default: his
    /// name is looked for in the transcript at rest (ADR-0245). When off,
    /// only the shortcut and the HUD wake him, and nothing is transcribed
    /// at rest.
    pub wake_word: bool,
    /// Push to talk (ADR-0245), `false` by default: when on, Jarvis hears
    /// only while the key or the button is held, neither his name nor a
    /// follow-up.
    pub push_to_talk: bool,
    /// Microphone, by `AudioDevice::id`; `None` follows the system default.
    #[serde(deserialize_with = "crate::required::option")]
    pub input_device: Option<String>,
    /// Voice by language: the id of a voice model of `models.lock`
    /// (ADR-0244). A missing one uses the language's first voice there; a
    /// language with no voice is not spoken.
    pub voices: BTreeMap<Lang, String>,
    /// Jarvis speaks its answers (`voice.output`, EF-14); when off they are
    /// only shown, `true` by default. Read at start; each `voice.output`
    /// records it.
    pub voice_output: bool,
    /// Echo cancellation: Jarvis removes its own voice from the
    /// microphone while it speaks, `true` by default. Off for hardware it
    /// does not suit, such as a headset or a device that cancels echo
    /// itself. Read by the listening thread, which runs the canceller.
    pub echo_cancellation: bool,
    /// The speech recognition model, light by default (ADR-0244). A model
    /// not installed yet is downloaded, and the light one transcribes until
    /// it is ready; the change applies without a restart.
    pub recognition_model: RecognitionModel,
    /// Thinking mode of the model (§6.2): slower, better on hard requests.
    pub thinking: bool,
    /// Jarvis keeps what the model chooses to remember and recalls the newest
    /// preferences and procedures in each turn (EF-29, « Retenir tes
    /// demandes »), `true` by default. Off, nothing new is kept and nothing is
    /// recalled; what was kept stays listed until it is erased.
    pub memory: bool,
    /// When nothing is said aloud.
    #[serde(deserialize_with = "crate::required::option")]
    pub quiet_hours: Option<QuietHours>,
    /// Check for updates every 6 hours (§6.8).
    pub auto_update_check: bool,
    /// Which releases Jarvis follows: the stable ones only, or the
    /// beta's first and then the stable ones. Compiled in from the release
    /// tag; a `config.toml` that leaves it out takes the build's channel, and
    /// a value the user changes is kept.
    pub update_channel: UpdateChannel,
    /// Fewer animations in the HUD (ENF-07); the system setting also counts.
    pub reduced_motion: bool,
    /// The telemetry at the bottom of the full screen (EF-13): the
    /// processor's and the graphics card's load, and the model's speed;
    /// `true` by default.
    pub show_telemetry: bool,
    /// Where the full screen's bar of functions sits; on the left by
    /// default.
    pub function_bar: FunctionBar,
    /// How the main window takes a screen, which one, and at what size
    /// (« Affichage »). Applied at once.
    pub display: DisplaySettings,
    /// How finely the model reads a screen capture (« Lecture de
    /// l'écran »); by default, the one the vision projector's place gives
    /// ([`ScreenReading::for_projector`]). A change starts the model server
    /// again.
    pub screen_reading: ScreenReading,
    /// The context the model is launched with (« Contexte »), chosen by
    /// Jarvis by default. A change of the size starts the model server again.
    pub context_size: ContextSize,
    /// What the language model runs on (« Carte graphique »), chosen by
    /// Jarvis by default. A change starts the model server again.
    pub graphics: GraphicsChoice,
    /// A small model finds the tools close to a request and gives them to the
    /// language model from the start (« Recherche des outils », ADR-0236),
    /// `true` by default. Off, its server stops and the language model loads
    /// the tools that wait by itself. Applied at once.
    pub tool_search: bool,
    /// The keys of the global shortcuts. Read at start; only
    /// `shortcut.set` changes them, once the system accepts the keys, so
    /// `settings.update` must leave them as they are.
    pub shortcuts: Shortcuts,
}

impl Default for CoreSettings {
    fn default() -> Self {
        Self {
            revision: 0,
            language: Lang::Fr,
            idle_timeout_ms: crate::Millis::new(8_000),
            auto_pause_ms: crate::Millis::new(60_000),
            follow_up_ms: crate::Millis::new(20_000),
            wake_word: true,
            push_to_talk: false,
            input_device: None,
            voices: BTreeMap::new(),
            voice_output: true,
            echo_cancellation: true,
            recognition_model: RecognitionModel::Light,
            thinking: false,
            memory: true,
            quiet_hours: None,
            auto_update_check: true,
            update_channel: UpdateChannel::default(),
            reduced_motion: false,
            show_telemetry: true,
            function_bar: FunctionBar::Left,
            display: DisplaySettings::default(),
            screen_reading: ScreenReading::default(),
            context_size: ContextSize::default(),
            graphics: GraphicsChoice::default(),
            tool_search: true,
            shortcuts: Shortcuts::default(),
        }
    }
}

/// Minutes in a day: [`QuietHours`] counts from 0 to this, excluded.
const MINUTES_A_DAY: u16 = 24 * 60;

/// Largest integer a JSON number carries without rounding (IEEE 754
/// `2^53 - 1`, `docs/rules/code.md`), also within `config.toml`'s signed
/// 64-bit integer range.
const MAX_DELAY_MS: u64 = (1_u64 << 53) - 1;

/// Why `settings.update` refuses a value; the message is shown to
/// the user, in the HUD's error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    /// A listening delay of 0 ms ends its window or the conversation the
    /// moment it starts: no request could ever be heard.
    #[error("{0} cannot be 0")]
    NoDelay(&'static str),
    /// A listening delay above `2^53 - 1`, which JSON numbers in the HUD
    /// cannot carry without rounding and `config.toml` cannot hold past
    /// `i64::MAX`.
    #[error("{0} is above the maximum safe integer (9007199254740991)")]
    DelayTooLarge(&'static str),
    /// A time of `quietHours` past the day's last minute.
    #[error("quiet hours go from minute 0 to 1439 of the day, not {0}")]
    QuietHours(u16),
}

impl CoreSettings {
    /// Checks each value against its own rule, before any of them applies.
    ///
    /// # Errors
    ///
    /// The first value that breaks its rule.
    pub fn check(&self) -> Result<(), SettingsError> {
        for (key, delay) in [
            ("idleTimeoutMs", self.idle_timeout_ms),
            ("followUpMs", self.follow_up_ms),
            ("autoPauseMs", self.auto_pause_ms),
        ] {
            if delay == crate::Millis::new(0) {
                return Err(SettingsError::NoDelay(key));
            }
            if delay.get() > MAX_DELAY_MS {
                return Err(SettingsError::DelayTooLarge(key));
            }
        }
        if let Some(hours) = self.quiet_hours {
            for minute in [hours.start_min, hours.end_min] {
                if minute >= MINUTES_A_DAY {
                    return Err(SettingsError::QuietHours(minute));
                }
            }
        }
        Ok(())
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
    /// A noise suppressor reshapes the voice on this microphone (a known
    /// virtual device, told by its name): Jarvis hears it badly, and the HUD
    /// offers a direct one.
    pub processed: bool,
}

#[cfg(test)]
mod tests {
    use super::{CoreSettings, MAX_DELAY_MS, QuietHours, SettingsError};

    #[test]
    fn the_defaults_pass() {
        assert_eq!(CoreSettings::default().check(), Ok(()));
    }

    #[test]
    fn each_value_out_of_its_range_is_refused() {
        let base = CoreSettings::default();
        let refused = [
            (
                CoreSettings {
                    idle_timeout_ms: crate::Millis::new(0),
                    ..base.clone()
                },
                SettingsError::NoDelay("idleTimeoutMs"),
            ),
            (
                CoreSettings {
                    follow_up_ms: crate::Millis::new(0),
                    ..base.clone()
                },
                SettingsError::NoDelay("followUpMs"),
            ),
            (
                CoreSettings {
                    auto_pause_ms: crate::Millis::new(0),
                    ..base.clone()
                },
                SettingsError::NoDelay("autoPauseMs"),
            ),
            (
                CoreSettings {
                    idle_timeout_ms: crate::Millis::new(MAX_DELAY_MS + 1),
                    ..base.clone()
                },
                SettingsError::DelayTooLarge("idleTimeoutMs"),
            ),
            (
                CoreSettings {
                    follow_up_ms: crate::Millis::new(MAX_DELAY_MS + 1),
                    ..base.clone()
                },
                SettingsError::DelayTooLarge("followUpMs"),
            ),
            (
                CoreSettings {
                    auto_pause_ms: crate::Millis::new(MAX_DELAY_MS + 1),
                    ..base.clone()
                },
                SettingsError::DelayTooLarge("autoPauseMs"),
            ),
            (
                CoreSettings {
                    quiet_hours: Some(QuietHours {
                        start_min: 1_320,
                        end_min: 1_440,
                    }),
                    ..base
                },
                SettingsError::QuietHours(1_440),
            ),
        ];
        for (settings, error) in refused {
            assert_eq!(settings.check(), Err(error));
        }
    }

    #[test]
    fn the_bounds_themselves_pass() {
        let settings = CoreSettings {
            idle_timeout_ms: crate::Millis::new(1),
            follow_up_ms: crate::Millis::new(MAX_DELAY_MS),
            quiet_hours: Some(QuietHours {
                start_min: 0,
                end_min: 1_439,
            }),
            ..CoreSettings::default()
        };
        assert_eq!(settings.check(), Ok(()));
    }
}
