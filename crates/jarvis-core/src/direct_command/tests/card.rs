//! Only an exact « oui » or « non » answers a card; every other phrase is a
//! request for the model.

use crate::direct_command::DirectCommand::{self, No, Yes};

#[test]
fn an_exact_oui_or_non_answers_as_a_transcript_writes_it() {
    for text in [
        "Oui.",
        "OUI !",
        "Oui, Jarvis.",
        "Jarvis, oui.",
        "Euh, oui.",
        "Yes!",
        "Uh, yes.",
        "Non.",
        "NON !",
        "Non, Jarvis.",
        "Euh, non.",
        "No.",
        "Um, no.",
    ] {
        let expected = if text.to_lowercase().contains("oui") || text.to_lowercase().contains("yes")
        {
            Yes
        } else {
            No
        };
        assert_eq!(DirectCommand::recognize(text), Some(expected), "{text}");
    }
}

#[test]
fn every_other_phrase_accepts_and_refuses_nothing() {
    for text in [
        "Ouais.",
        "Vas-y !",
        "Vas y.",
        "Vasy",
        "Je confirme.",
        "Oui oui.",
        "Ouais, vas-y.",
        "Oui, je confirme.",
        "Oui, Jarvis, vas-y, fais-le !",
        "Yeah, go ahead.",
        "Oui, je te dis oui, oui, oui.",
        "Mais oui, je t'ai dit oui !",
        "Oui oui oui, allez, vas-y.",
        "Yes, I said yes!",
        "Oui, s'il te plaît.",
        "Oui, lance.",
        "C'est bon, vas-y.",
        "Yes, please.",
        "Bien sûr que oui.",
        "Vas-y supprime.",
        "Oui, supprime.",
        "Oui, supprime-le.",
        "Oui, annule.",
        "Yes, cancel it.",
        "Tu peux l'envoyer.",
        "Supprime.",
        "Supprime-le.",
        "D'accord.",
        "Ok.",
        "All right.",
        "Oui, d'accord.",
        "Oui, vas-y.",
        "Annule.",
        "Annule-le.",
        "Non merci.",
        "Non, annule.",
        "Non, non.",
        "Nope.",
        "Nan.",
        "Non, laisse.",
        "Oui, mais…",
        "Ouais, non.",
        "Oui et non.",
        "Non, plutôt l'autre.",
    ] {
        assert_eq!(DirectCommand::recognize(text), None, "{text}");
    }
}

/// His own question, heard back whole or cut, holds no word that accepts a
/// card by itself.
#[test]
fn the_question_ends_on_no_word_that_accepts() {
    for tail in ["je le fais ?", "shall I?"] {
        let words: Vec<&str> = tail.split(' ').collect();
        for start in 0..words.len() {
            for end in start + 1..=words.len() {
                let heard = words[start..end].join(" ");
                assert_eq!(DirectCommand::recognize(&heard), None, "{heard}");
            }
        }
    }
}
