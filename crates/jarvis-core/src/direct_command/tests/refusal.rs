//! The refusals read over an open card only.

use crate::direct_command::{Refusal, StepVerb};

#[test]
fn a_short_refusal_is_read_over_a_card() {
    for text in [
        "Non.",
        "Non, laisse.",
        "Ouais non laisse.",
        "Oui mais non.",
        "Euh, non, annule.",
        "Laisse tomber.",
        "Finalement non, merci.",
        "Non, Jarvis, laisse tomber.",
        "Laisse, annule.",
        "Ne le supprime pas.",
        "N'annule pas !",
        "Surtout pas.",
        "Never mind.",
        "No, don't delete it.",
    ] {
        assert_eq!(Refusal::recognize(text), Some(Refusal::Plain), "{text}");
    }
    for text in ["Annule.", "Annule-le.", "Bon, annule.", "Cancel it."] {
        assert_eq!(
            Refusal::recognize(text),
            Some(Refusal::Verb(StepVerb::Cancel)),
            "{text}"
        );
    }
    for text in [
        "Supprime.",
        "Supprime-le !",
        "Bon, supprime les.",
        "Delete it.",
    ] {
        assert_eq!(
            Refusal::recognize(text),
            Some(Refusal::Verb(StepVerb::Delete)),
            "{text}"
        );
    }
    for text in ["D'accord.", "Ok.", "Bon, d'accord."] {
        assert_eq!(Refusal::recognize(text), Some(Refusal::Unsure), "{text}");
    }
}

#[test]
fn an_acceptance_a_request_or_another_command_is_no_refusal() {
    for text in [
        "",
        "Oui.",
        "Oui, supprime-le.",
        "Euh, oui, annule.",
        "Oui, d'accord.",
        "D'accord, et demain ?",
        "Non, oui, vas-y.",
        "Merci.",
        "C'est bon.",
        "Mais.",
        "Stop.",
        "Non, plutôt le dossier Photos.",
        "Annule le minuteur.",
        "Supprime le dossier Photos.",
        "Oui, supprime.",
        "Laisse la lumière allumée.",
        "Oui mais ne supprime pas tout.",
    ] {
        assert_eq!(Refusal::recognize(text), None, "{text}");
    }
}
