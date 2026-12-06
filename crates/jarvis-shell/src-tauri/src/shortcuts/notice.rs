//! The notices about the shortcuts, in the answers' language. They are only
//! shown, never said aloud.

use jarvis_protocol::{Lang, ShortcutAction, ShortcutState, ShortcutStatus};

/// A shortcut of the settings that does not work since the start, or
/// `None` when nothing needs telling: it works, or the session has no
/// global shortcut at all (logged; the settings show it).
pub(super) fn not_working(lang: Lang, status: &ShortcutStatus) -> Option<String> {
    let what = label(lang, status.action);
    let keys = &status.keys;
    Some(match (lang, status.state) {
        (_, ShortcutState::Active | ShortcutState::Unavailable) => return None,
        (Lang::Fr, ShortcutState::Refused) => format!(
            "Le raccourci {keys} ({what}) est pris par une autre application ou par le système : \
             choisissez-en un autre dans les réglages."
        ),
        (Lang::Fr, ShortcutState::Invalid) => format!(
            "Le raccourci {keys} ({what}) n'est pas valable : choisissez-en un autre dans les \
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
    match lang {
        Lang::Fr => {
            format!("Le raccourci {keys} marche, mais je n'ai pas pu enregistrer ce choix.")
        }
        Lang::En => format!("The shortcut {keys} works, but I could not save this choice."),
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
