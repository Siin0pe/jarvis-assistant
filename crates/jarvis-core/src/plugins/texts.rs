//! What the plugin host tells the user, in the answers' language (EF-03).

use crate::messages;
use jarvis_protocol::Lang;

/// A plugin given up after its restarts, offered a relaunch.
pub(super) fn given_up(lang: Lang, name: &str) -> String {
    messages::plugin_given_up(lang, name)
}

/// A plugin given up again right after the user turned it on: no question,
/// so nothing loops.
pub(super) fn given_up_again(lang: Lang, name: &str) -> String {
    messages::plugin_given_up_again(lang, name)
}

pub(super) fn not_recorded(lang: Lang, name: &str) -> String {
    messages::plugin_not_recorded(lang, name)
}

/// Dependent plugins turned off together with the one the user disabled
/// (ADR-0160).
pub(super) fn also_disabled(lang: Lang, names: &[String]) -> String {
    messages::plugins_also_disabled(lang, &messages::joined(lang, names))
}

#[cfg(test)]
mod tests {
    use super::{Lang, also_disabled};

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
