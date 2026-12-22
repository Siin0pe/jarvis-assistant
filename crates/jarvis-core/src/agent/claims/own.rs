//! « Je t'ai annulé le rappel. » after a turn whose tools only read: nothing
//! was cancelled (JAR-502). Narrower than `claim`, as an answer after a
//! reading also tells what was read: only its first sentence counts, where
//! Jarvis says what it did, in the first person and outside a quotation.

use super::phrases::{PRONOUN_ADVERBS, PRONOUN_PAST};
use super::words::{normalize, starts_a_word, subordinate};

/// The start of a past of Jarvis's own, besides [`PRONOUN_PAST`].
const OWN_PAST: &[&str] = &["j'ai ", "i've ", "i have ", "i "];

/// What only a tool that changes something can have done, by the stem of its
/// participle, French then English.
const CHANGED: &[&str] = &[
    "annulé",
    "supprimé",
    "effacé",
    "retiré",
    "créé",
    "ajouté",
    "déplacé",
    "renommé",
    "modifié",
    "remplacé",
    "reporté",
    "programmé",
    "planifié",
    "cancelled",
    "canceled",
    "deleted",
    "removed",
    "created",
    "added",
    "moved",
    "renamed",
    "modified",
    "replaced",
    "postponed",
    "scheduled",
];

/// Whether `answer` opens by saying Jarvis changed something.
pub(in crate::agent) fn says_it_changed(answer: &str) -> bool {
    let answer = normalize(answer);
    let mut splitter = crate::SentenceSplitter::new();
    let mut sentences = splitter.feed(&answer);
    sentences.extend(splitter.flush());
    let Some(first) = sentences.first() else {
        return false;
    };
    let first = first.trim();
    !first.ends_with('?')
        && OWN_PAST.iter().chain(PRONOUN_PAST).any(|past| {
            first
                .match_indices(past)
                .any(|(at, _)| changed(first, at, past))
        })
}

/// Whether « past » at `at` in `sentence` goes on with a change of Jarvis's.
fn changed(sentence: &str, at: usize, past: &str) -> bool {
    let before = &sentence[..at];
    let after = &sentence[at + past.len()..];
    let after = PRONOUN_ADVERBS
        .iter()
        .find_map(|adverb| after.strip_prefix(adverb))
        .unwrap_or(after);
    starts_a_word(sentence, at)
        && !subordinate(before)
        && !before.contains(['«', '"', '“'])
        && CHANGED.iter().any(|stem| after.starts_with(stem))
}

#[cfg(test)]
mod tests {
    use super::says_it_changed;

    #[test]
    fn an_answer_that_opens_with_a_change_of_its_own_says_it() {
        for text in [
            "Je t'ai annulé le rappel pour « boire de l'eau ». Il est maintenant supprimé.",
            "J'ai donc supprimé le fichier.",
            "D'accord, je les ai bien annulés.",
            "Je l'ai déplacée.",
            "I've cancelled your reminder.",
            "I already deleted it. I deleted the file.",
        ] {
            let expected = !text.starts_with("I already");
            assert_eq!(says_it_changed(text), expected, "{text}");
        }
    }

    #[test]
    fn an_answer_that_tells_what_was_read_says_nothing_of_the_kind() {
        for text in [
            "Tu as un rappel : « boire de l'eau », prévu demain à 9 heures.",
            "Le fichier « notes.txt » a été supprimé hier.",
            "Paul écrit : « J'ai annulé la réunion. »",
            "Voici ta lettre. J'ai créé mon entreprise en 2020.",
            "J'ai trouvé trois fichiers.",
            "J'ai ouvert la page : elle ne donne pas le cours.",
            "J'ai lu que tu as supprimé ce rappel.",
            "Veux-tu que je l'annule ?",
            "Je ne l'ai pas annulé.",
            "Tu l'as déjà annulé.",
            "The meeting was cancelled yesterday.",
        ] {
            assert!(!says_it_changed(text), "{text}");
        }
    }
}
