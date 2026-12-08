//! The list of what the model can change (JAR-192), each setting with its
//! category: direct, or asked on a card each time. What is not here, the
//! model cannot change. The categories are a proposal for the user to
//! confirm.

use jarvis_protocol::ShortcutAction;

/// A setting the model can change.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Setting {
    /// Its name in the tools.
    pub(crate) key: &'static str,
    /// The path that applies it.
    pub(crate) target: Target,
    /// Privacy or data sent online: a card each time, never « always ».
    pub(crate) needs_card: bool,
    /// What a value is, for the model.
    pub(crate) takes: &'static str,
    /// Its name in a French notice.
    pub(crate) fr: &'static str,
    /// Its name in an English notice.
    pub(crate) en: &'static str,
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

const BOOL: &str = "true or false";
const DELAY: &str = "a number of milliseconds";
const KEYS: &str = "keys such as \"Control+Shift+KeyP\"";

const fn direct(
    key: &'static str,
    target: Target,
    takes: &'static str,
    fr: &'static str,
    en: &'static str,
) -> Setting {
    Setting {
        key,
        target,
        needs_card: false,
        takes,
        fr,
        en,
    }
}

const fn asked(
    key: &'static str,
    target: Target,
    takes: &'static str,
    fr: &'static str,
    en: &'static str,
) -> Setting {
    Setting {
        needs_card: true,
        ..direct(key, target, takes, fr, en)
    }
}

/// Everything the model can change.
pub(crate) const SETTINGS: &[Setting] = &[
    direct(
        "language",
        Target::Core("/language"),
        "\"fr\" or \"en\"",
        "langue des réponses",
        "answer language",
    ),
    direct(
        "voiceOutput",
        Target::VoiceOutput,
        BOOL,
        "réponses à voix haute",
        "spoken answers",
    ),
    direct(
        "voiceFr",
        Target::Core("/voices/fr"),
        "a voice id, or null for the default",
        "voix française",
        "French voice",
    ),
    direct(
        "voiceEn",
        Target::Core("/voices/en"),
        "a voice id, or null for the default",
        "voix anglaise",
        "English voice",
    ),
    direct(
        "theme",
        Target::Appearance,
        "\"dark\" or \"light\"",
        "thème",
        "theme",
    ),
    direct(
        "profile",
        Target::Profile,
        "a model profile name",
        "profil du modèle",
        "model profile",
    ),
    direct(
        "thinking",
        Target::Core("/thinking"),
        BOOL,
        "mode réflexion",
        "thinking mode",
    ),
    direct(
        "inputDevice",
        Target::Core("/inputDevice"),
        "a microphone id, or null for the system's",
        "micro",
        "microphone",
    ),
    direct(
        "echoCancellation",
        Target::Core("/echoCancellation"),
        BOOL,
        "annulation d'écho",
        "echo cancellation",
    ),
    direct(
        "wakeWord",
        Target::Core("/wakeWord"),
        BOOL,
        "mot-clé « Jarvis »",
        "\"Jarvis\" wake word",
    ),
    direct(
        "wakeThreshold",
        Target::Core("/wakeThreshold"),
        "0 to 100",
        "sensibilité du mot-clé",
        "wake word sensitivity",
    ),
    direct(
        "idleTimeoutMs",
        Target::Core("/idleTimeoutMs"),
        DELAY,
        "attente après « Jarvis » (ms)",
        "wait after \"Jarvis\" (ms)",
    ),
    direct(
        "followUpMs",
        Target::Core("/followUpMs"),
        DELAY,
        "écoute après une réponse (ms)",
        "listening after an answer (ms)",
    ),
    direct(
        "autoPauseMs",
        Target::Core("/autoPauseMs"),
        DELAY,
        "pause automatique (ms)",
        "automatic pause (ms)",
    ),
    direct(
        "quietHours",
        Target::Core("/quietHours"),
        "{\"startMin\":0-1439,\"endMin\":0-1439} or null",
        "heures silencieuses",
        "quiet hours",
    ),
    direct(
        "reducedMotion",
        Target::Core("/reducedMotion"),
        BOOL,
        "animations réduites",
        "reduced motion",
    ),
    direct(
        "showTelemetry",
        Target::Core("/showTelemetry"),
        BOOL,
        "télémétrie affichée",
        "telemetry shown",
    ),
    direct(
        "shortcutWake",
        Target::Shortcut(ShortcutAction::Wake),
        KEYS,
        "raccourci de réveil",
        "wake shortcut",
    ),
    direct(
        "shortcutPause",
        Target::Shortcut(ShortcutAction::Pause),
        KEYS,
        "raccourci de pause",
        "pause shortcut",
    ),
    direct(
        "shortcutStop",
        Target::Shortcut(ShortcutAction::Stop),
        KEYS,
        "raccourci d'arrêt",
        "stop shortcut",
    ),
    asked(
        "memory",
        Target::Core("/memory"),
        BOOL,
        "mémoire de mes demandes",
        "memory of my requests",
    ),
    asked(
        "autoUpdateCheck",
        Target::Core("/autoUpdateCheck"),
        BOOL,
        "recherche des mises à jour",
        "update checks",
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
            assert!(!setting.fr.is_empty(), "{} has no French name", setting.key);
            assert!(
                !setting.en.is_empty(),
                "{} has no English name",
                setting.key
            );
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
