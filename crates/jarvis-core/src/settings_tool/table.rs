//! The list of what the model can change, each setting with its
//! category: direct, or asked on a card each time. What is not here, the
//! model cannot change. The categories of ADR-0052 are a proposal for the
//! user to confirm; the listening ones are decided (ADR-0055, ADR-0159).

use jarvis_protocol::{Lang, ShortcutAction};

use crate::messages;

/// A setting the model can change.
#[derive(Debug)]
pub(crate) struct Setting {
    /// Its name in the tools.
    pub(crate) key: &'static str,
    /// The path that applies it.
    pub(crate) target: Target,
    /// Privacy, data sent online, or listening and stopping: a card each
    /// time, never « always ».
    pub(crate) needs_card: bool,
    /// Whether the value is a delay in milliseconds, shown and spoken in
    /// seconds on the card and in notices.
    pub(crate) delay: bool,
    /// What a value is, for the model.
    pub(crate) takes: &'static str,
    /// Its name on the card and in a notice, in the reader's language.
    pub(crate) name: fn(Lang) -> String,
}

/// A key names one setting (a test holds it), so it says which this is; the
/// name's function is not compared.
impl PartialEq for Setting {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for Setting {}

/// The path of a change: the HUD's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// `settings.update`, the field at this JSON pointer.
    Core(&'static str),
    /// `voice.output`.
    VoiceOutput,
    /// `theme.select`.
    Appearance,
    /// `profile.select`.
    Profile,
    /// `shortcut.set`.
    Shortcut(ShortcutAction),
}

/// How Jarvis's own window takes the screen (ADR-0136).
pub(crate) const DISPLAY_MODE: Target = Target::Core("/display/mode");
/// Only the orb and the words on that window (ADR-0136).
pub(crate) const MINIMAL_VIEW: Target = Target::Core("/display/minimalView");

const BOOL: &str = "true or false";
const DELAY: &str = "a number of milliseconds";
const KEYS: &str = "keys such as \"Control+Shift+KeyP\"";

const fn direct(
    key: &'static str,
    target: Target,
    takes: &'static str,
    name: fn(Lang) -> String,
) -> Setting {
    Setting {
        key,
        target,
        needs_card: false,
        delay: false,
        takes,
        name,
    }
}

const fn asked(
    key: &'static str,
    target: Target,
    takes: &'static str,
    name: fn(Lang) -> String,
) -> Setting {
    Setting {
        needs_card: true,
        ..direct(key, target, takes, name)
    }
}

/// A delay during which Jarvis listens: asked on a card each time
/// (ADR-0055, ADR-0159).
const fn delay(key: &'static str, target: Target, name: fn(Lang) -> String) -> Setting {
    Setting {
        delay: true,
        ..asked(key, target, DELAY, name)
    }
}

/// Everything the model can change.
pub(crate) const SETTINGS: &[Setting] = &[
    direct(
        "language",
        Target::Core("/language"),
        "\"fr\" or \"en\"",
        messages::setting_language,
    ),
    direct(
        "voiceOutput",
        Target::VoiceOutput,
        BOOL,
        messages::setting_voice_output,
    ),
    direct(
        "voiceFr",
        Target::Core("/voices/fr"),
        "a voice id, or null for the default",
        messages::setting_voice_fr,
    ),
    direct(
        "voiceEn",
        Target::Core("/voices/en"),
        "a voice id, or null for the default",
        messages::setting_voice_en,
    ),
    direct(
        "theme",
        Target::Appearance,
        "\"dark\" or \"light\"",
        messages::setting_theme,
    ),
    direct(
        "profile",
        Target::Profile,
        "a model profile name",
        messages::setting_profile,
    ),
    direct(
        "thinking",
        Target::Core("/thinking"),
        BOOL,
        messages::setting_thinking,
    ),
    direct(
        "inputDevice",
        Target::Core("/inputDevice"),
        "a microphone id, or null for the system's",
        messages::setting_input_device,
    ),
    asked(
        "echoCancellation",
        Target::Core("/echoCancellation"),
        BOOL,
        messages::setting_echo_cancellation,
    ),
    direct(
        "recognitionModel",
        Target::Core("/recognitionModel"),
        "\"light\", \"medium\" or \"heavy\"",
        messages::setting_recognition_model,
    ),
    direct(
        "screenReading",
        Target::Core("/screenReading"),
        "\"fast\" (about 8 s per screen) or \"precise\" (about 27 s, reads small figures)",
        messages::setting_screen_reading,
    ),
    direct(
        "contextSize",
        Target::Core("/contextSize"),
        "\"automatic\", \"32k\", \"128k\" or \"256k\" (larger keeps more of the conversation, slower when the graphics card lacks room)",
        messages::setting_context_size,
    ),
    direct(
        "graphics",
        Target::Core("/graphics"),
        "\"automatic\", \"cuda\", \"vulkan\" or \"processor\"",
        messages::setting_graphics,
    ),
    direct(
        "wakeWord",
        Target::Core("/wakeWord"),
        BOOL,
        messages::setting_wake_word,
    ),
    direct(
        "pushToTalk",
        Target::Core("/pushToTalk"),
        "true (heard only while Space or the button is held) or false",
        messages::setting_push_to_talk,
    ),
    delay(
        "idleTimeoutMs",
        Target::Core("/idleTimeoutMs"),
        messages::setting_idle_timeout_ms,
    ),
    delay(
        "followUpMs",
        Target::Core("/followUpMs"),
        messages::setting_follow_up_ms,
    ),
    delay(
        "autoPauseMs",
        Target::Core("/autoPauseMs"),
        messages::setting_auto_pause_ms,
    ),
    direct(
        "quietHours",
        Target::Core("/quietHours"),
        "{\"startMin\":0-1439,\"endMin\":0-1439} or null",
        messages::setting_quiet_hours,
    ),
    direct(
        "reducedMotion",
        Target::Core("/reducedMotion"),
        BOOL,
        messages::setting_reduced_motion,
    ),
    direct(
        "showTelemetry",
        Target::Core("/showTelemetry"),
        BOOL,
        messages::setting_show_telemetry,
    ),
    direct(
        "functionBar",
        Target::Core("/functionBar"),
        "\"left\", \"top\" or \"right\"",
        messages::setting_function_bar,
    ),
    direct(
        "displayMode",
        DISPLAY_MODE,
        "\"fullscreen\", \"borderless\" (the task bar stays visible) or \"windowed\"",
        messages::setting_display_mode,
    ),
    direct(
        "minimalView",
        MINIMAL_VIEW,
        BOOL,
        messages::setting_minimal_view,
    ),
    direct(
        "shortcutWake",
        Target::Shortcut(ShortcutAction::Wake),
        KEYS,
        messages::setting_shortcut_wake,
    ),
    direct(
        "shortcutPause",
        Target::Shortcut(ShortcutAction::Pause),
        KEYS,
        messages::setting_shortcut_pause,
    ),
    asked(
        "shortcutStop",
        Target::Shortcut(ShortcutAction::Stop),
        KEYS,
        messages::setting_shortcut_stop,
    ),
    asked(
        "memory",
        Target::Core("/memory"),
        BOOL,
        messages::setting_memory,
    ),
    asked(
        "autoUpdateCheck",
        Target::Core("/autoUpdateCheck"),
        BOOL,
        messages::setting_auto_update_check,
    ),
    asked(
        "updateChannel",
        Target::Core("/updateChannel"),
        "\"live\" or \"beta\"",
        messages::setting_update_channel,
    ),
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_key_is_unique_and_readable_by_the_model() {
        let mut seen = HashSet::new();
        for setting in SETTINGS {
            assert!(!setting.key.is_empty(), "{setting:?}");
            assert!(
                setting.key.chars().all(|c| c.is_ascii_alphanumeric()),
                "{:?} is not a plain key",
                setting.key
            );
            assert!(seen.insert(setting.key), "{} is listed twice", setting.key);
        }
    }

    #[test]
    fn every_setting_says_what_it_takes_in_both_languages() {
        for setting in SETTINGS {
            assert!(!setting.takes.is_empty(), "{} takes nothing", setting.key);
            for lang in Lang::ALL {
                let name = (setting.name)(lang);
                assert!(!name.is_empty(), "{} has no name in {lang:?}", setting.key);
            }
        }
    }

    #[test]
    fn no_two_settings_apply_the_same_field() {
        let mut core = HashSet::new();
        let mut shortcuts = HashSet::new();
        for setting in SETTINGS {
            match setting.target {
                Target::Core(pointer) => {
                    assert!(
                        pointer.starts_with('/'),
                        "{} does not name a field of the settings: {pointer}",
                        setting.key
                    );
                    assert!(core.insert(pointer), "{pointer} is applied twice");
                }
                Target::Shortcut(action) => {
                    assert!(shortcuts.insert(action), "{action:?} is set twice");
                }
                Target::VoiceOutput | Target::Appearance | Target::Profile => {
                    // One setting each, by construction.
                }
            }
        }
        assert_eq!(
            shortcuts.len(),
            3,
            "wake, pause and stop each have a shortcut"
        );
    }

    #[test]
    fn the_voice_targets_name_the_two_languages() {
        let pointers: Vec<&str> = SETTINGS
            .iter()
            .filter_map(|setting| match setting.target {
                Target::Core(pointer) if pointer.starts_with("/voices/") => Some(pointer),
                _ => None,
            })
            .collect();
        assert_eq!(pointers, ["/voices/fr", "/voices/en"]);
    }
}
