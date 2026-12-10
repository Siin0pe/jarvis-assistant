//! A setting and its values as the user reads them, on the card and in the
//! notice of a change: its name, never its key, and a value with its unit,
//! in French or English (JAR-214).

use jarvis_protocol::{Lang, QuietHours};
use serde::Deserialize;
use serde_json::Value;

use super::table::{Setting, Target};

/// The name of `setting`.
pub(crate) fn name(lang: Lang, setting: &Setting) -> &'static str {
    match lang {
        Lang::Fr => setting.fr,
        Lang::En => setting.en,
    }
}

/// A value of `setting`, as the tools write it, said to the user. One with
/// no wording of its own (a voice, a profile, keys) stays as it is.
pub(crate) fn value(lang: Lang, setting: &Setting, value: &Value) -> String {
    // Every setting with a ceiling is a delay in milliseconds.
    if setting.ceiling_ms.is_some()
        && let Some(ms) = value.as_u64()
    {
        return seconds(lang, ms);
    }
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
        (_, _, Target::Core("/quietHours")) => {
            quiet_hours(lang, value).unwrap_or_else(|| value.to_string())
        }
        (_, Some(text), _) => text.to_owned(),
        _ => value.to_string(),
    }
}

/// What a card asks about: `setting` becoming `after`, and what it was
/// before when that is known (« before », not « now »: the history keeps the
/// sentence). The gate puts « Je vais » or « I will » before it.
pub(crate) fn question(
    lang: Lang,
    setting: &Setting,
    after: &Value,
    now: Option<&Value>,
) -> String {
    let name = name(lang, setting);
    let after = value(lang, setting, after);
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
    use crate::settings_tool::SETTINGS;

    fn setting(key: &str) -> &'static Setting {
        SETTINGS.iter().find(|setting| setting.key == key).unwrap()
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
            ("wakeThreshold", json!(70), "70", "70"),
            ("memory", json!(true), "activé", "on"),
            ("wakeWord", json!(false), "désactivé", "off"),
            ("theme", json!("light"), "clair", "light"),
            ("theme", json!("dark"), "sombre", "dark"),
            ("language", json!("en"), "anglais", "English"),
            ("language", json!("fr"), "français", "French"),
            ("updateChannel", json!("beta"), "bêta", "beta"),
            ("updateChannel", json!("live"), "stable", "stable"),
            ("voiceFr", Value::Null, "par défaut", "default"),
            ("voiceFr", json!("estelle"), "estelle", "estelle"),
            ("quietHours", Value::Null, "aucune", "none"),
            ("quietHours", hours, "de 22:00 à 07:05", "22:00 to 07:05"),
            ("shortcutStop", json!("Alt+KeyS"), "Alt+KeyS", "Alt+KeyS"),
        ] {
            assert_eq!(value(Lang::Fr, setting(key), &given), fr, "{key}");
            assert_eq!(value(Lang::En, setting(key), &given), en, "{key}");
        }
    }

    #[test]
    fn an_unknown_value_in_use_is_left_out_of_the_question() {
        let delay = setting("followUpMs");
        assert_eq!(
            question(Lang::Fr, delay, &json!(30_000), None),
            "Changer un réglage, écoute après une réponse : 30 s"
        );
        assert_eq!(
            question(Lang::En, delay, &json!(30_000), None),
            "Change a setting, listening after an answer: 30 s"
        );
    }
}
