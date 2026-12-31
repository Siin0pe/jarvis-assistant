//! What accepts a card, alone or with the verb of its step.

use std::fs;
use std::path::Path;

use jarvis_protocol::PluginManifest;

use crate::direct_command::DirectCommand::{self, ConfirmStep, No, Yes};
use crate::direct_command::{Refusal, StepVerb, words};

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
        "Supprimer Vacances et tout ce qu'il contient, définitivement si la corbeille est \
         désactivée ou trop petite, je le fais ?",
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

#[test]
fn an_agreement_accepts_over_a_card_only() {
    for text in [
        "D'accord.",
        "Euh, d'accord.",
        "OK, merci.",
        "Bon, d'accord, allez.",
        "All right.",
    ] {
        assert_eq!(DirectCommand::recognize(text), None, "{text}");
        assert_eq!(DirectCommand::over_a_card(text), Some(Yes), "{text}");
    }
    for (text, verb) in [
        ("Supprime.", StepVerb::Delete),
        ("Supprime-le.", StepVerb::Delete),
        ("Ok, supprime ça.", StepVerb::Delete),
        ("Ferme-la, s'il te plaît.", StepVerb::Close),
    ] {
        assert_eq!(
            DirectCommand::over_a_card(text),
            Some(ConfirmStep(verb)),
            "{text}"
        );
    }
    for text in [
        "Ok Jarvis.",
        "Jarvis, okay.",
        "",
        "Merci.",
        "C'est bon.",
        "Bien sûr.",
        "Annule.",
        "D'accord, annule.",
        "D'accord, attends.",
        "D'accord, mais pas celui-là.",
        "Ok, et demain ?",
        "Supprime pas.",
        "Supprime le dossier Photos.",
        "Non, d'accord.",
    ] {
        assert_eq!(DirectCommand::over_a_card(text), None, "{text}");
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
                assert_eq!(DirectCommand::over_a_card(&heard), None, "{heard}");
            }
        }
    }
}

/// The step of a built-in tool that asks for a card is told by the first word
/// of its summary: one whose text is changed to a verb no `StepVerb` knows
/// fails here, and « supprime-le » would no longer answer its card.
#[test]
fn the_summary_of_every_step_asked_starts_with_a_known_verb() {
    let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let mut asked = 0;
    for folder in fs::read_dir(plugins).unwrap() {
        let Ok(text) = fs::read_to_string(folder.unwrap().path().join("jarvis-plugin.toml")) else {
            continue;
        };
        let manifest = PluginManifest::from_toml(&text).unwrap();
        let tools = manifest.engine.iter().flat_map(|engine| &engine.tools);
        for tool in tools.filter(|tool| tool.effect.ask != jarvis_protocol::ToolAsk::Never) {
            asked += 1;
            let summary = tool.summary.as_ref().unwrap();
            for said in summary.values() {
                let first = words(said).swap_remove(0);
                let known = StepVerb::ALL.into_iter().any(|verb| verb.starts(&first));
                assert!(known, "{}: {said}", tool.name);
            }
        }
    }
    assert!(asked >= 10, "the manifests are read: {asked}");
}
