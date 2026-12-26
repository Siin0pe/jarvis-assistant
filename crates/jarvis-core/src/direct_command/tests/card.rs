//! What accepts a card, alone or with the verb of its step.

use crate::direct_command::DirectCommand::{self, ConfirmStep, No, Yes};
use crate::direct_command::{Refusal, StepVerb};

#[test]
fn a_yes_in_everyday_words_said_once_or_more_is_one_yes() {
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
        "Euh, oui.",
        "Euh… oui, euh, vas-y.",
        "Bah oui !",
        "Oui, s'il te plaît.",
        "Oui, lance.",
        "C'est bon, vas-y.",
        "Yes, please.",
        "Mais oui !",
        "Bien sûr que oui.",
    ] {
        assert_eq!(DirectCommand::recognize(text), Some(Yes), "{text}");
    }
}

#[test]
fn a_yes_that_says_to_delete_confirms_a_deletion_only() {
    for text in [
        "Vas-y supprime.",
        "Vas-y, supprime-le !",
        "Oui, supprime.",
        "Ouais efface.",
        "Oui, supprime-les.",
        "Supprime, je confirme.",
        "Oui, tu peux le supprimer.",
        "Yes, delete it.",
        "Euh, oui, supprime-le, merci.",
        "Oui, supprime ça.",
    ] {
        assert_eq!(
            DirectCommand::recognize(text),
            Some(ConfirmStep(StepVerb::Delete)),
            "{text}"
        );
    }
}

#[test]
fn a_yes_with_a_steps_verb_confirms_that_step() {
    for (text, verb) in [
        ("Euh, oui, annule.", StepVerb::Cancel),
        ("Oui, annule-le.", StepVerb::Cancel),
        ("Oui, tu peux l'annuler.", StepVerb::Cancel),
        ("Yes, cancel it.", StepVerb::Cancel),
        ("Vas-y, envoie-le.", StepVerb::Send),
        ("Tu peux l'envoyer.", StepVerb::Send),
        ("Oui, écris.", StepVerb::Write),
        ("Ouais, déplace-les.", StepVerb::Move),
        ("Oui, ferme-la.", StepVerb::Close),
        ("Tu peux la fermer.", StepVerb::Close),
        ("Oui, ouvre-le.", StepVerb::Open),
        ("Oui, lie-la.", StepVerb::Link),
    ] {
        assert_eq!(
            DirectCommand::recognize(text),
            Some(ConfirmStep(verb)),
            "{text}"
        );
    }
}

#[test]
fn a_no_with_more_words_refuses_a_card_and_is_no_command() {
    assert_eq!(DirectCommand::recognize("Euh, non."), Some(No));
    // With no card, the model reads them: they take back a request.
    for text in ["Non, non.", "Non merci.", "Non, annule."] {
        assert_eq!(DirectCommand::recognize(text), None, "{text}");
        assert_eq!(Refusal::recognize(text), Some(Refusal::Plain), "{text}");
    }
}

#[test]
fn what_is_not_plainly_a_yes_confirms_nothing() {
    for text in [
        // What Jarvis's own question may leave in the microphone.
        "Supprime.",
        "Supprime, supprime.",
        // Cut by a pause: « … photos seulement ».
        "Supprime-le.",
        "Supprime le…",
        "Delete it.",
        "Supprime les…",
        "Supprime la…",
        "Delete them.",
        "D'accord.",
        "Je vais supprimer Vacances.",
        "Supprimer Vacances et tout ce qu'il contient, d'accord ?",
        // A refusal, a doubt, another request.
        "Non, supprime pas.",
        "Ne supprime pas.",
        "Non, ne le supprime pas.",
        "Oui, non.",
        "Oui mais ne supprime pas tout.",
        "Vas-y supprime l'autre dossier.",
        "Supprime Vacances.",
        "Je ne confirme pas.",
        "Attends, supprime pas.",
        "Don't delete it.",
        // As good a refusal as a « oui » to a card that cancels.
        "Annule.",
        "Annule-le.",
        "Tu peux annuler.",
        // Two steps named, a surprise, a hesitation, what goes with a « oui ».
        "Oui, annule, supprime.",
        "Ah oui ?",
        "Oui, mais…",
        "Je te dis non, pas oui.",
        "Euh.",
        "Euh, d'accord.",
        "OK, merci.",
    ] {
        assert_eq!(DirectCommand::recognize(text), None, "{text}");
    }
}
