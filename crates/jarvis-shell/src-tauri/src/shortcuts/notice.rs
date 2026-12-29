//! The notices about the shortcuts, in the answers' language. They are only
//! shown, never said aloud.

use jarvis_protocol::{
    CatalogueError, Catalogues, Lang, MessageArgs, ShortcutAction, ShortcutState, ShortcutStatus,
};

/// A shortcut of the settings that does not work since the start, or
/// `None` when nothing needs telling: it works, or the session has no
/// global shortcut at all (logged; the settings show it).
///
/// # Errors
///
/// [`CatalogueError`] when a message is missing or cannot be formatted.
pub(super) fn not_working(
    catalogues: &Catalogues,
    lang: Lang,
    status: &ShortcutStatus,
) -> Result<Option<String>, CatalogueError> {
    let id = match status.state {
        ShortcutState::Active | ShortcutState::Unavailable => return Ok(None),
        ShortcutState::Refused => "shortcut-refused",
        ShortcutState::Invalid => "shortcut-invalid",
    };
    let what = label(catalogues, lang, status.action)?;
    let keys = shown(catalogues, lang, &status.keys)?;
    let args = MessageArgs::new().text("keys", &keys).text("what", &what);
    catalogues.format(lang, id, &args).map(Some)
}

/// New keys that work, but will not survive a restart.
///
/// # Errors
///
/// [`CatalogueError`] when a message is missing or cannot be formatted.
pub(super) fn not_recorded(
    catalogues: &Catalogues,
    lang: Lang,
    keys: &str,
) -> Result<String, CatalogueError> {
    let keys = shown(catalogues, lang, keys)?;
    let args = MessageArgs::new().text("keys", &keys);
    catalogues.format(lang, "shortcut-not-recorded", &args)
}

/// Keys as the settings hold them (`Control+Shift+KeyS`), each as the
/// keyboard shows it (`Ctrl + Maj + S`). The HUD has its own, longer list
/// (`keyLabels`, `src/lib/keys.ts`).
fn shown(catalogues: &Catalogues, lang: Lang, keys: &str) -> Result<String, CatalogueError> {
    let names = keys
        .split('+')
        .map(|key| key_name(catalogues, lang, key.trim()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(names.join(" + "))
}

fn key_name(catalogues: &Catalogues, lang: Lang, key: &str) -> Result<String, CatalogueError> {
    match key {
        "Control" | "Ctrl" => Ok("Ctrl".to_owned()),
        "Shift" => catalogues.format(lang, "shortcut-key-shift", &MessageArgs::new()),
        "Space" => catalogues.format(lang, "shortcut-key-space", &MessageArgs::new()),
        "Super" | "Meta" | "Command" | "Cmd" | "Win" => Ok(super_key().to_owned()),
        _ => Ok(key
            .strip_prefix("Key")
            .or_else(|| key.strip_prefix("Digit"))
            .filter(|rest| !rest.is_empty())
            .unwrap_or(key)
            .to_owned()),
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

fn label(
    catalogues: &Catalogues,
    lang: Lang,
    action: ShortcutAction,
) -> Result<String, CatalogueError> {
    let id = match action {
        ShortcutAction::Wake => "shortcut-action-wake",
        ShortcutAction::Pause => "shortcut-action-pause",
        ShortcutAction::Stop => "shortcut-action-stop",
    };
    catalogues.format(lang, id, &MessageArgs::new())
}

#[cfg(test)]
mod tests {
    use super::{
        Catalogues, Lang, ShortcutAction, ShortcutState, ShortcutStatus, not_recorded, not_working,
        shown,
    };

    fn texts() -> Catalogues {
        crate::i18n::catalogues().unwrap()
    }

    #[test]
    fn keys_are_written_as_the_keyboard_shows_them() {
        let texts = texts();
        assert_eq!(
            shown(&texts, Lang::Fr, "Control+Shift+KeyS").unwrap(),
            "Ctrl + Maj + S"
        );
        assert_eq!(
            shown(&texts, Lang::Fr, "Control+Space").unwrap(),
            "Ctrl + Espace"
        );
        assert_eq!(shown(&texts, Lang::Fr, "Alt+Digit5").unwrap(), "Alt + 5");
        assert_eq!(
            shown(&texts, Lang::En, "Control+Shift+KeyS").unwrap(),
            "Ctrl + Shift + S"
        );
        assert_eq!(shown(&texts, Lang::Fr, "Alt+F5").unwrap(), "Alt + F5");
    }

    #[test]
    fn a_shortcut_not_recorded_says_what_happens_at_the_next_start() {
        let texts = texts();
        assert_eq!(
            not_recorded(&texts, Lang::Fr, "Control+Shift+KeyS").unwrap(),
            "Le raccourci Ctrl + Maj + S marche, mais il sera perdu au prochain démarrage."
        );
        assert_eq!(
            not_recorded(&texts, Lang::En, "Control+Shift+KeyS").unwrap(),
            "The shortcut Ctrl + Shift + S works, but it will be lost at the next start."
        );
    }

    #[test]
    fn a_refused_shortcut_asks_for_another_one_in_tutoiement() {
        let texts = texts();
        let status = ShortcutStatus {
            action: ShortcutAction::Stop,
            keys: "Control+Shift+KeyS".to_owned(),
            state: ShortcutState::Refused,
        };
        assert_eq!(
            not_working(&texts, Lang::Fr, &status).unwrap().as_deref(),
            Some(
                "Le raccourci Ctrl + Maj + S (arrêter la conversation) est pris par une autre \
                 application ou par le système : choisis-en un autre dans les réglages."
            )
        );
        assert_eq!(
            not_working(&texts, Lang::En, &status).unwrap().as_deref(),
            Some(
                "The shortcut Ctrl + Shift + S (end the conversation) is held by another \
                 application or by the system: choose another one in the settings."
            )
        );
    }

    #[test]
    fn every_shortcut_notice_exists_in_both_languages() {
        let texts = texts();
        for lang in Lang::ALL {
            for action in [
                ShortcutAction::Wake,
                ShortcutAction::Pause,
                ShortcutAction::Stop,
            ] {
                for state in [ShortcutState::Refused, ShortcutState::Invalid] {
                    let status = ShortcutStatus {
                        action,
                        keys: "Control+Space".to_owned(),
                        state,
                    };
                    let said = not_working(&texts, lang, &status).unwrap();
                    assert!(said.is_some(), "{lang:?} {action:?} {state:?}");
                }
            }
        }
    }
}
