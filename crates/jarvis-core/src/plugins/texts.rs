//! What the plugin host tells the user, in the answers' language (EF-03).

use jarvis_protocol::Lang;

/// A plugin given up after its restarts, offered a relaunch (JAR-176).
pub(super) fn given_up(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Fr => format!(
            "La fonction {name} ne répond plus, je l'ai coupée. Tu veux que je la relance ?"
        ),
        Lang::En => format!(
            "The {name} plugin stopped answering, I turned it off. Do you want me to restart it?"
        ),
    }
}

/// A plugin given up again right after the user turned it on: no question,
/// so nothing loops (JAR-176).
pub(super) fn given_up_again(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Fr => {
            format!("La fonction {name} a replanté aussitôt relancée : je la laisse coupée.")
        }
        Lang::En => format!("The {name} plugin crashed again right away: I'm leaving it off."),
    }
}

pub(super) fn not_recorded(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Fr => {
            format!("La fonction {name} reprendra son ancien réglage au prochain démarrage.")
        }
        Lang::En => format!("The {name} plugin will go back to its old setting at the next start."),
    }
}
