//! « Le rappel a été supprimé »: an action claimed in the passive, with no
//! « je » to read it from (JAR-484). It counts only when the sentence opens
//! with a thing Jarvis acts on: « Le château a été créé en 1200 » tells a
//! fact, and « une fois que le rappel a été supprimé » a condition.

use super::phrases::{
    ACTION_PARTICIPLES, OWN_THINGS, PASSIVE_AUXILIARIES, PASSIVE_PARTICIPLES_EN,
    REMINDER_CONFIRMED, REMINDER_PARTICIPLES, SENTENCE_LEADS, THING_DETERMINERS,
};

/// Whether `sentence`, normalized, says something of Jarvis's was acted on.
pub(super) fn claimed(sentence: &str) -> bool {
    let sentence = after_lead(sentence);
    opens_with_own_thing(sentence)
        && PASSIVE_AUXILIARIES.iter().any(|auxiliary| {
            sentence.split_once(auxiliary).is_some_and(|(_, after)| {
                ACTION_PARTICIPLES
                    .iter()
                    .chain(PASSIVE_PARTICIPLES_EN)
                    .any(|stem| after.starts_with(stem))
            })
        })
}

/// Whether `sentence`, normalized, is « le rappel est bien programmé », and
/// nothing between the reminder and its verb: « le rappel précise que la
/// réunion est bien annulée » tells what a file says.
pub(super) fn confirms_a_reminder(sentence: &str) -> bool {
    let words = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let sentence = after_lead(&words);
    let after = THING_DETERMINERS
        .iter()
        .filter_map(|determiner| sentence.strip_prefix(determiner))
        .find_map(|rest| {
            REMINDER_CONFIRMED
                .iter()
                .find_map(|start| rest.strip_prefix(start))
        });
    after.is_some_and(|after| {
        REMINDER_PARTICIPLES
            .iter()
            .any(|participle| after.starts_with(participle))
    })
}

/// Whether `text`, the start of an answer, may still open such a sentence:
/// « le », « le rap » and « le rappel de » may, « le ch » cannot.
pub(super) fn could_begin(text: &str) -> bool {
    let text = after_lead(text);
    THING_DETERMINERS.iter().any(|determiner| {
        determiner.starts_with(text)
            || text.strip_prefix(determiner).is_some_and(|rest| {
                OWN_THINGS
                    .iter()
                    .any(|thing| thing.starts_with(rest) || rest.starts_with(thing))
            })
    })
}

/// Whether `sentence` opens with a determiner, then a thing Jarvis acts on,
/// singular or plural.
fn opens_with_own_thing(sentence: &str) -> bool {
    THING_DETERMINERS
        .iter()
        .filter_map(|determiner| sentence.strip_prefix(determiner))
        .any(|rest| {
            let noun = rest
                .split(|c: char| !c.is_alphanumeric())
                .next()
                .unwrap_or_default();
            OWN_THINGS
                .iter()
                .any(|thing| noun == *thing || noun.strip_suffix(['s', 'x']) == Some(*thing))
        })
}

/// `sentence` without the word that may open it (« Voilà, le rappel… »).
fn after_lead(sentence: &str) -> &str {
    SENTENCE_LEADS
        .iter()
        .find_map(|lead| sentence.strip_prefix(lead)?.strip_prefix(", "))
        .unwrap_or(sentence)
}

#[cfg(test)]
mod tests {
    use super::super::{Claim, Watch, claim, could_begin};

    #[test]
    fn an_action_said_in_the_passive_is_a_claim() {
        for text in [
            "Le rappel de boire de l'eau de 18h53 a été supprimé.",
            "Le volume du son a été réglé à 30 %.",
            "Voilà, le rappel a bien été annulé.",
            "Tes rappels ont été supprimés.",
            "La fenêtre a été fermée.",
            "Le rappel « sortir les poubelles » est bien programmé pour demain à 18 heures.",
            "Ta préférence a été enregistrée !",
            "The reminder has been deleted.",
            "Your files have been moved.",
        ] {
            assert_eq!(claim(text), Some(Claim::Action), "{text}");
        }
    }

    #[test]
    fn a_fact_a_denial_a_condition_and_a_question_claim_nothing() {
        for text in [
            "Le château a été créé en 1200.",
            "La loi a été modifiée en 2019.",
            "Le rappel n'a pas été supprimé.",
            "Aucun rappel n'a été créé.",
            "Une fois que le rappel a été supprimé, il ne sonne plus.",
            "Le rappel a été supprimé ?",
            "Le rappel sonne à 18 h 53.",
            "Ton rappel est programmé pour demain à 9 heures.",
            "Le rappel est bien celui de demain.",
            "L'événement est maintenant fermé au public.",
            "The event is now closed to the public.",
            "The reminder has not been deleted.",
        ] {
            assert_eq!(claim(text), None, "{text}");
        }
    }

    #[test]
    fn only_a_start_that_may_become_a_claim_waits() {
        for text in ["Le", "Le rap", "Le rappel de boire", "Voilà, le vol"] {
            assert!(could_begin(text, Watch::ActionOnly), "{text}");
        }
        for text in ["Le ch", "La capitale", "Il fait", "Paris"] {
            assert!(!could_begin(text, Watch::ActionOnly), "{text}");
        }
    }
}
