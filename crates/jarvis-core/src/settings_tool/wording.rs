//! A setting and its values as the user reads them, on the card and in the
//! notice of a change: its name, never its key, and a value with its unit,
//! in French or English.

use std::time::Duration;

use jarvis_protocol::Lang;
use serde_json::Value;

use super::table::{Setting, worded};
use super::{Change, NewValue};
use crate::messages;

mod en;
mod fr;

/// The name of `setting`.
pub(crate) fn name(lang: Lang, setting: &Setting) -> String {
    (setting.name)(lang)
}

/// A value of `setting`, as the tools write it, shown to the user. Keys as
/// the HUD writes them (« Ctrl+Maj+S »); one with no wording of its own (a
/// voice, a custom profile) stays as it is.
pub(crate) fn value(lang: Lang, setting: &Setting, value: &Value) -> String {
    if setting.is_delay()
        && let Some(ms) = value.as_u64()
    {
        return seconds(lang, ms);
    }
    worded(lang, setting, value)
}

/// A value of `setting` as Jarvis says it: a delay in words (« 30
/// secondes »).
pub(crate) fn said(lang: Lang, setting: &Setting, value: &Value) -> String {
    if setting.is_delay()
        && let Some(ms) = value.as_u64()
    {
        return seconds_said(lang, ms);
    }
    worded(lang, setting, value)
}

/// The step of a change as Jarvis says it, after « Je vais » or « I will »:
/// the setting's name and its new value; the card shows the one before.
pub(crate) fn step(lang: Lang, change: &Change) -> String {
    let name = name(lang, change.setting);
    let after = said(lang, change.setting, &change.after);
    messages::step_set_setting(lang, &name, &after)
}

/// « de » before `value`, « d' » before a vowel: « d'activé », « de 20
/// secondes ».
pub(crate) fn from(lang: Lang, value: &str) -> String {
    let vowels = match lang {
        Lang::Fr => fr::VOWELS,
        Lang::En => en::VOWELS,
    };
    let vowel = value
        .chars()
        .next()
        .is_some_and(|first| vowels.contains(first));
    messages::setting_from(lang, value, if vowel { "yes" } else { "no" })
}

/// What a card asks about: the setting of `change` becoming its new value,
/// and what it was before when that is known (« before », not « now »: the
/// history keeps the sentence). The gate puts « Je vais » or « I will »
/// before it.
pub(crate) fn question(lang: Lang, change: &Change, now: Option<&Value>) -> String {
    let setting = change.setting;
    let name = name(lang, setting);
    let after = value(lang, setting, &change.after);
    let now = now.map(|now| value(lang, setting, now));
    match now {
        Some(now) => messages::question_with_before(lang, &name, &after, &now),
        None => messages::question_setting(lang, &name, &after),
    }
}

/// What the user is told once `change` ran: the value the setting has, which
/// holds too when it already had it.
pub(crate) fn changed(lang: Lang, change: &Change) -> String {
    let setting = change.setting;
    let (name, after) = (name(lang, setting), value(lang, setting, &change.after));
    // The model's profile changes once the answer ends.
    let later = matches!(change.value, NewValue::Profile(_));
    if later {
        messages::setting_asked(lang, &name, &after)
    } else {
        messages::setting_in_place(lang, &name, &after)
    }
}

/// `ms` in seconds, with no more decimals than it needs.
fn seconds(lang: Lang, ms: u64) -> String {
    let (whole, rest) = (ms / 1_000, ms % 1_000);
    if rest == 0 {
        return format!("{whole} s");
    }
    let decimals = format!("{rest:03}");
    let number = messages::decimal_number(lang, &whole.to_string(), decimals.trim_end_matches('0'));
    format!("{number} s")
}

/// `ms` in words: « 30 secondes », « 1,5 seconde », « 2 seconds ».
fn seconds_said(lang: Lang, ms: u64) -> String {
    let number = seconds(lang, ms);
    let number = number.trim_end_matches(" s");
    // Each catalogue's plural rule picks the unit: French puts the singular
    // under two, English only on one.
    let seconds = Duration::from_millis(ms).as_secs_f64();
    messages::seconds_said(lang, number, seconds)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        Change, Lang, Setting, Value, en, fr, messages, name, question, said, step, value,
    };
    use crate::settings_tool::{SETTINGS, change};

    fn setting(key: &str) -> &'static Setting {
        SETTINGS.iter().find(|setting| setting.key == key).unwrap()
    }

    fn asked(key: &str, value: &Value) -> Change {
        change(&json!({ "key": key, "value": value })).unwrap()
    }

    #[test]
    fn every_language_has_a_name_in_every_language() {
        for lang in Lang::ALL {
            for named in Lang::ALL {
                let name = messages::value_language(lang, named.code());
                assert_ne!(name, named.code(), "{lang:?} {named:?}");
            }
        }
    }

    #[test]
    fn a_name_shows_no_key_nor_unit() {
        for setting in SETTINGS {
            for lang in [Lang::Fr, Lang::En] {
                let name = name(lang, setting);
                assert!(!name.contains("(ms)"), "{name}");
                assert!(!name.contains("Ms"), "{name}");
            }
        }
    }

    #[test]
    fn each_value_is_said_with_its_unit_in_both_languages() {
        let hours = json!({ "startMin": 1_320, "endMin": 425 });
        for (key, given, fr, en) in [
            ("idleTimeoutMs", json!(8_000), "8 s", "8 s"),
            ("followUpMs", json!(1_500), "1,5 s", "1.5 s"),
            ("autoPauseMs", json!(60_005), "60,005 s", "60.005 s"),
            ("memory", json!(true), "activé", "on"),
            ("wakeWord", json!(false), "désactivé", "off"),
            ("pushToTalk", json!(true), "activé", "on"),
            ("theme", json!("light"), "clair", "light"),
            ("theme", json!("dark"), "sombre", "dark"),
            ("language", json!("en"), "anglais", "English"),
            ("language", json!("fr"), "français", "French"),
            ("updateChannel", json!("beta"), "bêta", "beta"),
            ("updateChannel", json!("live"), "stable", "stable"),
            ("functionBar", json!("left"), "gauche", "left"),
            ("functionBar", json!("top"), "haut", "top"),
            ("functionBar", json!("right"), "droite", "right"),
            (
                "displayMode",
                json!("fullscreen"),
                "plein écran",
                "full screen",
            ),
            (
                "displayMode",
                json!("borderless"),
                "plein écran fenêtré",
                "borderless window",
            ),
            ("displayMode", json!("windowed"), "fenêtré", "windowed"),
            ("recognitionModel", json!("light"), "léger", "light"),
            ("recognitionModel", json!("medium"), "moyen", "medium"),
            ("recognitionModel", json!("heavy"), "lourd", "heavy"),
            ("screenReading", json!("fast"), "rapide", "fast"),
            ("screenReading", json!("precise"), "précise", "precise"),
            (
                "contextSize",
                json!("automatic"),
                "automatique",
                "automatic",
            ),
            ("contextSize", json!("128k"), "128k", "128k"),
            ("graphics", json!("automatic"), "automatique", "automatic"),
            ("graphics", json!("cuda"), "CUDA", "CUDA"),
            ("graphics", json!("vulkan"), "Vulkan", "Vulkan"),
            ("graphics", json!("processor"), "processeur", "processor"),
            ("voiceFr", Value::Null, "par défaut", "default"),
            ("profile", json!("light"), "léger", "light"),
            ("profile", json!("standard"), "standard", "standard"),
            ("profile", json!("mon-modele"), "mon-modele", "mon-modele"),
            ("voiceFr", json!("estelle"), "estelle", "estelle"),
            ("quietHours", Value::Null, "aucune", "none"),
            ("quietHours", hours, "de 22:00 à 07:05", "22:00 to 07:05"),
            ("shortcutStop", json!("Alt+KeyS"), "Alt+S", "Alt+S"),
            (
                "shortcutStop",
                json!("Control+Shift+KeyS"),
                "Ctrl+Maj+S",
                "Ctrl+Shift+S",
            ),
            ("shortcutPause", json!("Super+Digit7"), "Super+7", "Super+7"),
            (
                "shortcutWake",
                json!("Control+Space"),
                "Ctrl+Espace",
                "Ctrl+Space",
            ),
            (
                "shortcutWake",
                json!("Alt+Numpad4"),
                "Alt+Pavé 4",
                "Alt+Numpad 4",
            ),
            ("shortcutWake", json!("Alt+F9"), "Alt+F9", "Alt+F9"),
        ] {
            assert_eq!(value(Lang::Fr, setting(key), &given), fr, "{key}");
            assert_eq!(value(Lang::En, setting(key), &given), en, "{key}");
        }
    }

    #[test]
    fn a_delay_is_said_in_words_and_a_step_names_only_the_new_value() {
        let delay = setting("followUpMs");
        for (ms, fr, en) in [
            (30_000, "30 secondes", "30 seconds"),
            (1_500, "1,5 seconde", "1.5 seconds"),
            (1_000, "1 seconde", "1 second"),
        ] {
            assert_eq!(said(Lang::Fr, delay, &json!(ms)), fr);
            assert_eq!(said(Lang::En, delay, &json!(ms)), en);
        }
        assert_eq!(
            step(Lang::Fr, &asked("followUpMs", &json!(30_000))),
            "passer le réglage écoute après une réponse à 30 secondes"
        );
        assert_eq!(
            step(Lang::En, &asked("echoCancellation", &json!(false))),
            "set the echo cancellation to off"
        );
        let stop = asked("shortcutStop", &json!("Control+Shift+KeyS"));
        let keys = step(Lang::Fr, &stop);
        assert_eq!(keys, "passer le réglage raccourci d'arrêt à Ctrl+Maj+S");
    }

    #[test]
    fn an_unknown_value_in_use_is_left_out_of_the_question() {
        let delay = asked("followUpMs", &json!(30_000));
        assert_eq!(
            question(Lang::Fr, &delay, None),
            "Changer un réglage, écoute après une réponse : 30 s"
        );
        assert_eq!(
            question(Lang::En, &delay, None),
            "Change a setting, listening after an answer: 30 s"
        );
    }
}
