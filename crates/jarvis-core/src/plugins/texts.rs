//! What the plugin host tells the user, in the answers' language (EF-03).

use std::borrow::Cow;

use jarvis_protocol::Lang;

/// A plugin given up after its restarts, offered a relaunch.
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
/// so nothing loops.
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

/// Dependent plugins turned off together with the one the user disabled
/// (ADR-0157).
pub(super) fn also_disabled(lang: Lang, names: &[String]) -> String {
    match lang {
        Lang::Fr => format!("J'ai aussi désactivé {}.", joined(names, "et")),
        Lang::En => format!("I also turned off {}.", joined(names, "and")),
    }
}

/// `items` in one list: « a, b et c ».
fn joined<'a>(items: &'a [String], and: &str) -> Cow<'a, str> {
    match items.split_last() {
        Some((last, [])) => Cow::Borrowed(last.as_str()),
        Some((last, rest)) => Cow::Owned(format!("{} {and} {last}", rest.join(", "))),
        None => Cow::Borrowed(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|&item| item.to_owned()).collect()
    }

    #[test]
    fn also_disabled_joins_one_two_and_three_names() {
        let fr = |items: &[&str]| also_disabled(Lang::Fr, &names(items));
        let en = |items: &[&str]| also_disabled(Lang::En, &names(items));
        assert_eq!(fr(&["Révisions"]), "J'ai aussi désactivé Révisions.");
        assert_eq!(
            fr(&["Bureautique", "Révisions"]),
            "J'ai aussi désactivé Bureautique et Révisions."
        );
        assert_eq!(fr(&["A", "B", "C"]), "J'ai aussi désactivé A, B et C.");
        assert_eq!(en(&["Revisions"]), "I also turned off Revisions.");
        assert_eq!(
            en(&["Office", "Revisions"]),
            "I also turned off Office and Revisions."
        );
        assert_eq!(en(&["A", "B", "C"]), "I also turned off A, B and C.");
    }
}
