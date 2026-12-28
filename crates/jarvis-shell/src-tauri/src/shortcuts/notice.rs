//! The notices about the shortcuts, in the answers' language. They are only
//! shown, never said aloud.

use jarvis_protocol::{Lang, ShortcutAction, ShortcutState, ShortcutStatus};

/// A shortcut of the settings that does not work since the start, or
/// `None` when nothing needs telling: it works, or the session has no
/// global shortcut at all (logged; the settings show it).
pub(super) fn not_working(lang: Lang, status: &ShortcutStatus) -> Option<String> {
    let what = label(lang, status.action);
    let keys = shown(lang, &status.keys);
    Some(match (lang, status.state) {
        (_, ShortcutState::Active | ShortcutState::Unavailable) => return None,
        (Lang::Fr, ShortcutState::Refused) => format!(
            "Le raccourci {keys} ({what}) est pris par une autre application ou par le système : \
             choisis-en un autre dans les réglages."
        ),
        (Lang::Fr, ShortcutState::Invalid) => format!(
            "Le raccourci {keys} ({what}) n'est pas valable : choisis-en un autre dans les \
             réglages."
        ),
        (Lang::En, ShortcutState::Refused) => format!(
            "The shortcut {keys} ({what}) is held by another application or by the system: \
             choose another one in the settings."
        ),
        (Lang::En, ShortcutState::Invalid) => format!(
            "The shortcut {keys} ({what}) is not valid: choose another one in the settings."
        ),
    })
}

/// New keys that work, but will not survive a restart.
pub(super) fn not_recorded(lang: Lang, keys: &str) -> String {
    let keys = shown(lang, keys);
    match lang {
        Lang::Fr => {
            format!("Le raccourci {keys} marche, mais il sera perdu au prochain démarrage.")
        }
        Lang::En => format!("The shortcut {keys} works, but it will be lost at the next start."),
    }
}

/// Keys as the settings hold them (`Control+Shift+KeyS`), each as the
/// keyboard shows it (`Ctrl + Maj + S`). The HUD has its own, longer list
/// (`keyLabels`, `src/lib/keys.ts`).
fn shown(lang: Lang, keys: &str) -> String {
    keys.split('+')
        .map(|key| key_name(lang, key.trim()))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn key_name(lang: Lang, key: &str) -> String {
    match (lang, key) {
        (_, "Control" | "Ctrl") => "Ctrl".to_owned(),
        (Lang::Fr, "Shift") => "Maj".to_owned(),
        (Lang::Fr, "Space") => "Espace".to_owned(),
        (_, "Super" | "Meta" | "Command" | "Cmd" | "Win") => super_key().to_owned(),
        _ => key
            .strip_prefix("Key")
            .or_else(|| key.strip_prefix("Digit"))
            .filter(|rest| !rest.is_empty())
            .unwrap_or(key)
            .to_owned(),
    }
}

/// The Super key as each system names it, as the HUD's `SUPER_KEY_NAMES` does.
fn super_key() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Win",
        "macos" => "Cmd",
        _ => "Super",
    }
}

fn label(lang: Lang, action: ShortcutAction) -> &'static str {
    match (lang, action) {
        (Lang::Fr, ShortcutAction::Wake) => "réveiller Jarvis",
        (Lang::Fr, ShortcutAction::Pause) => "mettre en pause",
        (Lang::Fr, ShortcutAction::Stop) => "arrêter la conversation",
        (Lang::En, ShortcutAction::Wake) => "wake Jarvis",
        (Lang::En, ShortcutAction::Pause) => "pause",
        (Lang::En, ShortcutAction::Stop) => "end the conversation",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_written_as_the_keyboard_shows_them() {
        assert_eq!(shown(Lang::Fr, "Control+Shift+KeyS"), "Ctrl + Maj + S");
        assert_eq!(shown(Lang::Fr, "Control+Space"), "Ctrl + Espace");
        assert_eq!(shown(Lang::Fr, "Alt+Digit5"), "Alt + 5");
        assert_eq!(shown(Lang::En, "Control+Shift+KeyS"), "Ctrl + Shift + S");
        assert_eq!(shown(Lang::Fr, "Alt+F5"), "Alt + F5");
    }

    #[test]
    fn a_shortcut_not_recorded_says_what_happens_at_the_next_start() {
        assert_eq!(
            not_recorded(Lang::Fr, "Control+Shift+KeyS"),
            "Le raccourci Ctrl + Maj + S marche, mais il sera perdu au prochain démarrage."
        );
    }

    #[test]
    fn a_refused_shortcut_asks_for_another_one_in_tutoiement() {
        let status = ShortcutStatus {
            action: ShortcutAction::Stop,
            keys: "Control+Shift+KeyS".to_owned(),
            state: ShortcutState::Refused,
        };
        assert_eq!(
            not_working(Lang::Fr, &status).as_deref(),
            Some(
                "Le raccourci Ctrl + Maj + S (arrêter la conversation) est pris par une autre \
                 application ou par le système : choisis-en un autre dans les réglages."
            )
        );
    }
}
