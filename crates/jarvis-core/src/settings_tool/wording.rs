//! A setting and its values as the user reads them, on the card and in the
//! notice of a change: its name, never its key, and a value with its unit,
//! in French or English.

use jarvis_protocol::{HudView, Lang, QuietHours};
use serde::Deserialize;
use serde_json::Value;

use super::table::{Setting, Target};
use super::{Change, NewValue};

/// The name of `setting`.
pub(crate) fn name(lang: Lang, setting: &Setting) -> &'static str {
    match lang {
        Lang::Fr => setting.fr,
        Lang::En => setting.en,
    }
}

/// A value of `setting`, as the tools write it, shown to the user. Keys as
/// the HUD writes them (« Ctrl+Maj+S »); one with no wording of its own (a
/// voice, a custom profile) stays as it is.
pub(crate) fn value(lang: Lang, setting: &Setting, value: &Value) -> String {
    if setting.delay
        && let Some(ms) = value.as_u64()
    {
        return seconds(lang, ms);
    }
    worded(lang, setting, value)
}

/// A value of `setting` as Jarvis says it: a delay in words (« 30
/// secondes »).
pub(crate) fn said(lang: Lang, setting: &Setting, value: &Value) -> String {
    if setting.delay
        && let Some(ms) = value.as_u64()
    {
        return seconds_said(lang, ms);
    }
    worded(lang, setting, value)
}

/// The step of a change as Jarvis says it, after « Je vais » or « I will »:
/// the setting's name and its new value; the card shows the one before. A
/// view opened changes no setting, and is said as what it does.
pub(crate) fn step(lang: Lang, change: &Change) -> String {
    if let NewValue::View(view) = &change.value {
        let (verb, shown) = opening(lang, view);
        return format!("{} {shown}", verb.to_lowercase());
    }
    let name = name(lang, change.setting);
    let after = said(lang, change.setting, &change.after);
    match lang {
        Lang::Fr => format!("passer le réglage {name} à {after}"),
        Lang::En => format!("set the {name} to {after}"),
    }
}

/// « Afficher » and `view`, which `settings.set` opens instead of changing a
/// setting.
fn opening(lang: Lang, view: &HudView) -> (&'static str, &'static str) {
    match (lang, view) {
        (Lang::Fr, HudView::Orb) => ("Afficher", "l'orbe"),
        (Lang::Fr, _) => ("Afficher", "la grande fenêtre"),
        (Lang::En, HudView::Orb) => ("Show", "the orb"),
        (Lang::En, _) => ("Show", "the large window"),
    }
}

/// « de » before `value`, « d' » before a vowel: « d'activé », « de 20
/// secondes ».
pub(crate) fn from(value: &str) -> String {
    let vowel = value
        .chars()
        .next()
        .is_some_and(|first| "aàâeéèêiîoôuûyAÀÂEÉÈÊIÎOÔUÛY".contains(first));
    if vowel {
        format!("d'{value}")
    } else {
        format!("de {value}")
    }
}

/// A value that is not a delay, in words.
fn worded(lang: Lang, setting: &Setting, value: &Value) -> String {
    let words = |fr: &str, en: &str| {
        match lang {
            Lang::Fr => fr,
            Lang::En => en,
        }
        .to_owned()
    };
    match (value, value.as_str(), setting.target) {
        (Value::Bool(true), ..) => words("activé", "on"),
        (Value::Bool(false), ..) => words("désactivé", "off"),
        (Value::Null, _, Target::Core("/quietHours")) => words("aucune", "none"),
        (Value::Null, ..) => words("par défaut", "default"),
        (_, Some("dark"), Target::Appearance) => words("sombre", "dark"),
        (_, Some("light"), Target::Appearance) => words("clair", "light"),
        (_, Some("fr"), Target::Core("/language")) => words("français", "French"),
        (_, Some("en"), Target::Core("/language")) => words("anglais", "English"),
        (_, Some("beta"), Target::Core("/updateChannel")) => words("bêta", "beta"),
        (_, Some("live"), Target::Core("/updateChannel")) => words("stable", "stable"),
        (_, Some("left"), Target::Core("/functionBar")) => words("gauche", "left"),
        (_, Some("top"), Target::Core("/functionBar")) => words("haut", "top"),
        (_, Some("right"), Target::Core("/functionBar")) => words("droite", "right"),
        (_, Some("fullscreen"), Target::Core("/display/mode")) => {
            words("plein écran", "full screen")
        }
        (_, Some("borderless"), Target::Core("/display/mode")) => {
            words("plein écran fenêtré", "borderless window")
        }
        (_, Some("windowed"), Target::Core("/display/mode")) => words("fenêtré", "windowed"),
        (_, Some("medium"), Target::Core("/recognitionModel")) => words("moyen", "medium"),
        (_, Some("heavy"), Target::Core("/recognitionModel")) => words("lourd", "heavy"),
        (_, Some("fast"), Target::Core("/screenReading")) => words("rapide", "fast"),
        (_, Some("precise"), Target::Core("/screenReading")) => words("précise", "precise"),
        (_, Some("automatic"), Target::Core("/contextSize" | "/graphics")) => {
            words("automatique", "automatic")
        }
        (_, Some("cuda"), Target::Core("/graphics")) => words("CUDA", "CUDA"),
        (_, Some("vulkan"), Target::Core("/graphics")) => words("Vulkan", "Vulkan"),
        (_, Some("processor"), Target::Core("/graphics")) => words("processeur", "processor"),
        // A profile by its name on the settings screen, and the light
        // recognition model.
        (_, Some("light"), Target::Profile | Target::Core("/recognitionModel")) => {
            words("léger", "light")
        }
        (_, Some("standard"), Target::Profile) => words("standard", "standard"),
        (_, _, Target::Core("/quietHours")) => {
            quiet_hours(lang, value).unwrap_or_else(|| value.to_string())
        }
        (_, Some(keys_held), Target::Shortcut(_)) => keys(lang, keys_held),
        (_, Some(text), _) => text.to_owned(),
        _ => value.to_string(),
    }
}

/// What a card asks about: the setting of `change` becoming its new value,
/// and what it was before when that is known (« before », not « now »: the
/// history keeps the sentence); or the view it opens. The gate puts « Je
/// vais » or « I will » before it.
pub(crate) fn question(lang: Lang, change: &Change, now: Option<&Value>) -> String {
    if let NewValue::View(view) = &change.value {
        let (verb, shown) = opening(lang, view);
        return format!("{verb} {shown}");
    }
    let setting = change.setting;
    let name = name(lang, setting);
    let after = value(lang, setting, &change.after);
    let now = now.map(|now| value(lang, setting, now));
    match (lang, now) {
        (Lang::Fr, Some(now)) => {
            format!("Changer un réglage, {name} : {after} (avant : {now})")
        }
        (Lang::Fr, None) => format!("Changer un réglage, {name} : {after}"),
        (Lang::En, Some(now)) => format!("Change a setting, {name}: {after} (before: {now})"),
        (Lang::En, None) => format!("Change a setting, {name}: {after}"),
    }
}

/// What the user is told once `change` ran: the value the setting has, which
/// holds too when it already had it, or the view asked for.
pub(crate) fn changed(lang: Lang, change: &Change) -> String {
    if let NewValue::View(view) = &change.value {
        let (_, shown) = opening(lang, view);
        return match lang {
            Lang::Fr => format!("Affichage demandé : {shown}"),
            Lang::En => format!("Display asked for: {shown}"),
        };
    }
    let setting = change.setting;
    let (name, after) = (name(lang, setting), value(lang, setting, &change.after));
    // The model's profile changes once the answer ends.
    let later = matches!(change.value, NewValue::Profile(_));
    match (lang, later) {
        (Lang::Fr, false) => format!("Réglage en place, {name} : {after}"),
        (Lang::Fr, true) => format!("Réglage demandé, {name} : {after}"),
        (Lang::En, false) => format!("Setting in place, {name}: {after}"),
        (Lang::En, true) => format!("Setting asked for, {name}: {after}"),
    }
}

/// `ms` in seconds, with no more decimals than it needs.
fn seconds(lang: Lang, ms: u64) -> String {
    let (whole, rest) = (ms / 1_000, ms % 1_000);
    if rest == 0 {
        return format!("{whole} s");
    }
    let point = match lang {
        Lang::Fr => ',',
        Lang::En => '.',
    };
    let decimals = format!("{rest:03}");
    format!("{whole}{point}{} s", decimals.trim_end_matches('0'))
}

/// `ms` in words: « 30 secondes », « 1,5 seconde », « 2 seconds ».
fn seconds_said(lang: Lang, ms: u64) -> String {
    let number = seconds(lang, ms);
    let number = number.trim_end_matches(" s");
    // French puts the singular under two, English only on one.
    let one = match lang {
        Lang::Fr => ms < 2_000,
        Lang::En => ms == 1_000,
    };
    let unit = match (lang, one) {
        (Lang::Fr, true) => "seconde",
        (Lang::Fr, false) => "secondes",
        (Lang::En, true) => "second",
        (Lang::En, false) => "seconds",
    };
    format!("{number} {unit}")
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
    let fr = lang == Lang::Fr;
    let named = match key.to_ascii_lowercase().as_str() {
        "control" | "ctrl" => Some("Ctrl"),
        "shift" => Some(if fr { "Maj" } else { "Shift" }),
        "alt" | "option" => Some("Alt"),
        "super" | "win" | "meta" | "command" | "cmd" => Some("Super"),
        "space" => Some(if fr { "Espace" } else { "Space" }),
        "enter" => Some(if fr { "Entrée" } else { "Enter" }),
        "escape" => Some(if fr { "Échap" } else { "Esc" }),
        "tab" => Some("Tab"),
        "delete" => Some(if fr { "Suppr" } else { "Delete" }),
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
        return if fr {
            format!("Pavé {digit}")
        } else {
            format!("Numpad {digit}")
        };
    }
    key.to_owned()
}

/// Quiet hours as clock times; `None` when `value` is not some.
fn quiet_hours(lang: Lang, value: &Value) -> Option<String> {
    let hours = QuietHours::deserialize(value).ok()?;
    let clock = |minutes: u16| format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let (start, end) = (clock(hours.start_min), clock(hours.end_min));
    Some(match lang {
        Lang::Fr => format!("de {start} à {end}"),
        Lang::En => format!("{start} to {end}"),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::settings_tool::{SETTINGS, change};

    fn setting(key: &str) -> &'static Setting {
        SETTINGS.iter().find(|setting| setting.key == key).unwrap()
    }

    fn asked(key: &str, value: &Value) -> Change {
        change(&json!({ "key": key, "value": value })).unwrap()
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
