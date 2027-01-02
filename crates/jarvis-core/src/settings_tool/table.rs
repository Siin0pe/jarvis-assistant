//! The list of what the model can change, each setting with its
//! category: direct, or asked on a card each time. What is not here, the
//! model cannot change. The categories of ADR-0239 are a proposal for the
//! user to confirm; the listening ones are decided (ADR-0239).
//!
//! Each setting also declares what kind of value it takes and the label of
//! each of its values, so the model's error, `settings.get`, the card and
//! the notice all read from here.

use jarvis_protocol::{Lang, QuietHours, ShortcutAction};
use serde::Deserialize;
use serde_json::Value as Json;

use self::values::{
    APPEARANCE, CONTEXT_SIZE, DISPLAY_MODES, FUNCTION_BAR, GRAPHICS, LANGUAGE, PROFILE_NAMES,
    RECOGNITION_MODEL, SCREEN_READING, UPDATE_CHANNEL, ValueKind,
};
use crate::messages;

mod values;

/// A setting the model can change.
#[derive(Debug)]
pub(crate) struct Setting {
    /// Its name in the tools.
    pub(crate) key: &'static str,
    /// The path that applies it.
    pub(crate) target: Target,
    /// Privacy, data sent online, or listening and stopping: a card each
    /// time, never "always".
    pub(crate) needs_card: bool,
    /// What kind of value it takes and how its values read in words.
    value: ValueKind,
    /// What the model reads beyond the value's type, when its values need
    /// a word.
    note: &'static str,
    /// The window's display, whose result says that no window was opened:
    /// the orb may be up instead.
    pub(crate) of_window: bool,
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

impl Setting {
    /// What the model reads of the setting's value: its nature, the values
    /// it allows and its note.
    pub(crate) fn takes(&self) -> String {
        let kind = self.value.takes();
        if self.note.is_empty() {
            kind
        } else {
            format!("{kind} ({})", self.note)
        }
    }

    /// Whether `value` may be one of the setting's: a setting with a closed
    /// list takes only a listed name, the others are judged by their type.
    pub(crate) fn allows(&self, value: &Json) -> bool {
        match self.value {
            ValueKind::Closed(closed) => closed.lists(value),
            _ => true,
        }
    }

    /// Whether the value is a delay in milliseconds.
    pub(crate) fn is_delay(&self) -> bool {
        matches!(self.value, ValueKind::Delay)
    }
}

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

/// How Jarvis's own window takes the screen (ADR-0247).
pub(crate) const DISPLAY_MODE: Target = Target::Core("/display/mode");
/// Only the orb and the words on that window (ADR-0247).
const MINIMAL_VIEW: Target = Target::Core("/display/minimalView");

const fn direct(
    key: &'static str,
    target: Target,
    value: ValueKind,
    name: fn(Lang) -> String,
) -> Setting {
    Setting {
        key,
        target,
        needs_card: false,
        value,
        note: "",
        of_window: false,
        name,
    }
}

const fn asked(
    key: &'static str,
    target: Target,
    value: ValueKind,
    name: fn(Lang) -> String,
) -> Setting {
    Setting {
        needs_card: true,
        ..direct(key, target, value, name)
    }
}

/// A delay during which Jarvis listens: asked on a card each time
/// (ADR-0239).
const fn delay(key: &'static str, target: Target, name: fn(Lang) -> String) -> Setting {
    asked(key, target, ValueKind::Delay, name)
}

const fn noting(mut setting: Setting, note: &'static str) -> Setting {
    setting.note = note;
    setting
}

const fn of_window(mut setting: Setting) -> Setting {
    setting.of_window = true;
    setting
}

/// Everything the model can change.
pub(crate) const SETTINGS: &[Setting] = &[
    direct(
        "language",
        Target::Core("/language"),
        ValueKind::Closed(LANGUAGE),
        messages::setting_language,
    ),
    direct(
        "voiceOutput",
        Target::VoiceOutput,
        ValueKind::Switch,
        messages::setting_voice_output,
    ),
    direct(
        "voiceFr",
        Target::Core("/voices/fr"),
        ValueKind::Voice,
        messages::setting_voice_fr,
    ),
    direct(
        "voiceEn",
        Target::Core("/voices/en"),
        ValueKind::Voice,
        messages::setting_voice_en,
    ),
    direct(
        "theme",
        Target::Appearance,
        ValueKind::Closed(APPEARANCE),
        messages::setting_theme,
    ),
    direct(
        "profile",
        Target::Profile,
        ValueKind::Profile,
        messages::setting_profile,
    ),
    direct(
        "thinking",
        Target::Core("/thinking"),
        ValueKind::Switch,
        messages::setting_thinking,
    ),
    direct(
        "inputDevice",
        Target::Core("/inputDevice"),
        ValueKind::Microphone,
        messages::setting_input_device,
    ),
    asked(
        "echoCancellation",
        Target::Core("/echoCancellation"),
        ValueKind::Switch,
        messages::setting_echo_cancellation,
    ),
    direct(
        "recognitionModel",
        Target::Core("/recognitionModel"),
        ValueKind::Closed(RECOGNITION_MODEL),
        messages::setting_recognition_model,
    ),
    noting(
        direct(
            "screenReading",
            Target::Core("/screenReading"),
            ValueKind::Closed(SCREEN_READING),
            messages::setting_screen_reading,
        ),
        "fast takes about 8 s per screen; precise takes about 27 s and reads small figures",
    ),
    noting(
        direct(
            "contextSize",
            Target::Core("/contextSize"),
            ValueKind::Closed(CONTEXT_SIZE),
            messages::setting_context_size,
        ),
        "larger keeps more of the conversation, slower when the graphics card lacks room",
    ),
    direct(
        "graphics",
        Target::Core("/graphics"),
        ValueKind::Closed(GRAPHICS),
        messages::setting_graphics,
    ),
    direct(
        "toolSearch",
        Target::Core("/toolSearch"),
        ValueKind::Switch,
        messages::setting_tool_search,
    ),
    direct(
        "wakeWord",
        Target::Core("/wakeWord"),
        ValueKind::Switch,
        messages::setting_wake_word,
    ),
    noting(
        direct(
            "pushToTalk",
            Target::Core("/pushToTalk"),
            ValueKind::Switch,
            messages::setting_push_to_talk,
        ),
        "when true, Jarvis hears only while Space or the button is held",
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
        ValueKind::QuietHours,
        messages::setting_quiet_hours,
    ),
    direct(
        "reducedMotion",
        Target::Core("/reducedMotion"),
        ValueKind::Switch,
        messages::setting_reduced_motion,
    ),
    direct(
        "showTelemetry",
        Target::Core("/showTelemetry"),
        ValueKind::Switch,
        messages::setting_show_telemetry,
    ),
    direct(
        "functionBar",
        Target::Core("/functionBar"),
        ValueKind::Closed(FUNCTION_BAR),
        messages::setting_function_bar,
    ),
    noting(
        of_window(direct(
            "displayMode",
            DISPLAY_MODE,
            ValueKind::Closed(DISPLAY_MODES),
            messages::setting_display_mode,
        )),
        "borderless keeps the task bar visible",
    ),
    of_window(direct(
        "minimalView",
        MINIMAL_VIEW,
        ValueKind::Switch,
        messages::setting_minimal_view,
    )),
    direct(
        "shortcutWake",
        Target::Shortcut(ShortcutAction::Wake),
        ValueKind::Keys,
        messages::setting_shortcut_wake,
    ),
    direct(
        "shortcutPause",
        Target::Shortcut(ShortcutAction::Pause),
        ValueKind::Keys,
        messages::setting_shortcut_pause,
    ),
    asked(
        "shortcutStop",
        Target::Shortcut(ShortcutAction::Stop),
        ValueKind::Keys,
        messages::setting_shortcut_stop,
    ),
    asked(
        "memory",
        Target::Core("/memory"),
        ValueKind::Switch,
        messages::setting_memory,
    ),
    asked(
        "autoUpdateCheck",
        Target::Core("/autoUpdateCheck"),
        ValueKind::Switch,
        messages::setting_auto_update_check,
    ),
    asked(
        "updateChannel",
        Target::Core("/updateChannel"),
        ValueKind::Closed(UPDATE_CHANNEL),
        messages::setting_update_channel,
    ),
];

/// `value` of `setting` in `lang`, in words.
pub(crate) fn worded(lang: Lang, setting: &Setting, value: &Json) -> String {
    if value.is_null() {
        return if matches!(setting.value, ValueKind::QuietHours) {
            messages::value_none(lang)
        } else {
            messages::value_default(lang)
        };
    }
    match setting.value {
        ValueKind::Switch => match value.as_bool() {
            Some(true) => messages::value_on(lang),
            Some(false) => messages::value_off(lang),
            None => value.to_string(),
        },
        ValueKind::Delay => value.to_string(),
        ValueKind::Closed(closed) => closed.label(lang, value),
        ValueKind::Voice | ValueKind::Microphone => text_of(value),
        ValueKind::Profile => value
            .as_str()
            .and_then(|name| {
                PROFILE_NAMES
                    .iter()
                    .find(|known| known.wire == name)
                    .map(|known| known.label.in_lang(lang))
            })
            .unwrap_or_else(|| text_of(value)),
        ValueKind::Keys => value
            .as_str()
            .map_or_else(|| value.to_string(), |keys_held| keys(lang, keys_held)),
        ValueKind::QuietHours => quiet_hours(lang, value).unwrap_or_else(|| value.to_string()),
    }
}

/// A text value as written, or any other JSON value as it prints.
fn text_of(value: &Json) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// Keys as the settings hold them (`Control+Shift+KeyS`), as the HUD's
/// keyboard labels write them (`Ctrl+Maj+S`, `listening.ts`). A key the
/// list does not know keeps its name.
fn keys(lang: Lang, keys: &str) -> String {
    keys.split('+')
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(|key| key_label(lang, key))
        .collect::<Vec<_>>()
        .join("+")
}

/// One key of [`keys`].
fn key_label(lang: Lang, key: &str) -> String {
    let worded: Option<fn(Lang) -> String> = match key.to_ascii_lowercase().as_str() {
        "shift" => Some(messages::key_shift),
        "space" => Some(messages::key_space),
        "enter" => Some(messages::key_enter),
        "escape" => Some(messages::key_escape),
        "delete" => Some(messages::key_delete),
        _ => None,
    };
    if let Some(worded) = worded {
        return worded(lang);
    }
    let named = match key.to_ascii_lowercase().as_str() {
        "control" | "ctrl" => Some("Ctrl"),
        "alt" | "option" => Some("Alt"),
        "super" | "win" | "meta" | "command" | "cmd" => Some("Super"),
        "tab" => Some("Tab"),
        _ => None,
    };
    if let Some(named) = named {
        return named.to_owned();
    }
    for prefix in ["Key", "Digit"] {
        if let Some(rest) = key.strip_prefix(prefix)
            && rest.chars().count() == 1
        {
            return rest.to_owned();
        }
    }
    if let Some(digit) = key.strip_prefix("Numpad")
        && digit.chars().count() == 1
    {
        return messages::key_numpad(lang, digit);
    }
    // A copy: a key with no other name is its own label.
    key.to_owned()
}

/// Quiet hours as clock times; `None` when `value` is not some.
fn quiet_hours(lang: Lang, value: &Json) -> Option<String> {
    let hours = QuietHours::deserialize(value).ok()?;
    let clock = |minutes: u16| format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let (start, end) = (clock(hours.start_min), clock(hours.end_min));
    Some(messages::hours_range(lang, &start, &end))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Lang, SETTINGS, Target};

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
            assert!(!setting.takes().is_empty(), "{} takes nothing", setting.key);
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
