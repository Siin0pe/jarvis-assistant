use std::collections::HashSet;

use proptest::prelude::*;
use proptest::sample::select;

use super::*;

use DirectCommand::{
    CloseFollowUp, ConfirmStep, EndSession, Interrupt, MuteVoice, NewConversation, No, Pause,
    Presence, Repeat, Shorter, UnmuteVoice, Yes,
};

#[test]
fn recognizes_each_family_as_a_transcript_writes_it() {
    for (text, command) in [
        ("Stop.", Interrupt),
        (" stop ", Interrupt),
        ("Arrête !", Interrupt),
        ("Tais-toi.", Interrupt),
        ("Tais toi", Interrupt),
        ("Attends…", Interrupt),
        ("Jarvis, stop !", Interrupt),
        ("JARVIS stop", Interrupt),
        ("Jarvis… Jarvis, stop !", Interrupt),
        ("Stop, Jarvis, Jarvis.", Interrupt),
        ("Ça suffit.", Interrupt),
        ("That’s enough.", Interrupt),
        ("Be quiet!", Interrupt),
        ("Wait.", Interrupt),
        ("Stoppe !", Interrupt),
        ("STOPP", Interrupt),
        ("Arrete.", Interrupt),
        ("Ca suffit !", Interrupt),
        ("Stop toi.", Interrupt),
        ("Stop-toi !", Interrupt),
        ("Stoppe-toi.", Interrupt),
        ("Arrête-toi.", Interrupt),
        ("Arrête toi !", Interrupt),
        ("Arrêtes-toi.", Interrupt),
        ("Arrêtez !", Interrupt),
        ("Arrêtez-vous.", Interrupt),
        ("Taisez-vous.", Interrupt),
        ("Chut !", Interrupt),
        ("Chut, Jarvis.", Interrupt),
        ("Silence !", Interrupt),
        ("Stop it!", Interrupt),
        ("Stop talking.", Interrupt),
        ("Shut up!", Interrupt),
        ("Quiet.", Interrupt),
        ("Hush.", Interrupt),
        ("Shush!", Interrupt),
        ("Enough!", Interrupt),
        ("Merci.", CloseFollowUp),
        ("Merci Jarvis !", CloseFollowUp),
        ("C’est bon.", CloseFollowUp),
        ("C'est tout, Jarvis.", CloseFollowUp),
        ("Laisse tomber.", CloseFollowUp),
        ("Thanks!", CloseFollowUp),
        ("Thank you.", CloseFollowUp),
        ("That's all.", CloseFollowUp),
        ("Never mind.", CloseFollowUp),
        ("Jarvis, pause.", Pause),
        ("Pause !", Pause),
        ("Arrête de m’écouter.", Pause),
        ("Jarvis, arrête de m'écouter !", Pause),
        ("Stop listening to me.", Pause),
        ("Arrête de me répondre.", Pause),
        ("Jarvis, arrête de répondre !", Pause),
        ("Ne me réponds plus.", Pause),
        ("Ne réponds plus, Jarvis.", Pause),
        ("Stop answering.", Pause),
        ("Stop answering me!", Pause),
        ("Stop responding.", Pause),
        ("Laisse-moi tranquille.", Pause),
        ("Laisse moi tranquille un moment, Jarvis.", Pause),
        ("Leave me alone!", Pause),
        ("Leave me alone for a while.", Pause),
        ("Arrête d’écouter.", EndSession),
        ("Arrête d'écouter, Jarvis.", EndSession),
        ("Au revoir !", EndSession),
        ("Au revoir Jarvis.", EndSession),
        ("Stop listening.", EndSession),
        ("Goodbye!", EndSession),
        ("Répète.", Repeat),
        ("Jarvis, répète !", Repeat),
        ("Repeat.", Repeat),
        ("Plus court.", Shorter),
        ("Shorter.", Shorter),
        ("Oui.", Yes),
        ("Yes!", Yes),
        ("Non.", No),
        ("No.", No),
        ("« Non »", No),
        ("Nouvelle conversation.", NewConversation),
        ("Jarvis, on recommence !", NewConversation),
        ("New conversation.", NewConversation),
        ("Start over.", NewConversation),
        ("Réponds par écrit.", MuteVoice),
        ("Coupe ta voix.", MuteVoice),
        ("Tais-toi pour de bon.", MuteVoice),
        ("Text only.", MuteVoice),
        ("Mute your voice.", MuteVoice),
        ("Reparle !", UnmuteVoice),
        ("Remets ta voix.", UnmuteVoice),
        ("Speak again.", UnmuteVoice),
        ("Voice on.", UnmuteVoice),
        ("Jarvis, es-tu là ?", Presence),
        ("Es-tu là, Jarvis ?", Presence),
        ("Tu es là ?", Presence),
        ("Jarvis, tu es là ?", Presence),
        ("Are you there?", Presence),
    ] {
        assert_eq!(DirectCommand::recognize(text), Some(command), "{text}");
    }
}

#[test]
fn a_phrase_close_to_a_command_goes_to_the_model() {
    for text in [
        "",
        "Jarvis",
        "Jarvis, Jarvis",
        "…",
        "Stop le minuteur.",
        "Stop, en fait cherche-moi la météo.",
        "Stop and tell me the weather.",
        "Comment arrêter Windows ?",
        "Arrête la musique.",
        "Arrêtez le minuteur.",
        "Arrêtez-vous à la boulangerie.",
        "Stop toi aussi de fumer.",
        "Chut, le bébé dort, baisse la musique.",
        "Taisez-vous les enfants, j'écoute la radio.",
        "Shut up and dance with me.",
        "Stop talking about the weather and tell me the time.",
        "Attends deux minutes puis rappelle-moi.",
        "Merci pour la recette, et pour demain ?",
        "Merci beaucoup.",
        "C'est bon pour la santé ?",
        "C'est tout ce que tu sais ?",
        "Thanks for nothing, what else?",
        "Mets la musique en pause.",
        "Mets-toi en pause dans dix minutes.",
        "Pause the music.",
        "Arrête d'écouter la radio.",
        "Arrête de m'écouter quand je chante.",
        "Stop listening to me when I sing.",
        "Dis à Paul de me laisser tranquille.",
        "Laisse-moi tranquille avec tes rappels et lis mes mails.",
        "Leave me alone with that file, open the other one.",
        "Au revoir, je pars en vacances demain, note-le.",
        "Dis au revoir à Paul.",
        "Goodbye message for Anna.",
        "Répète après moi : bonjour.",
        "Repeat the last alarm every day.",
        "Plus court chemin vers Lyon.",
        "Le plus court possible.",
        "Shorter than what?",
        "Oui mais non.",
        "Oui, et ajoute du sel.",
        "Non, l'autre fichier.",
        "Yes please send it to Paul.",
        "No idea.",
        "Stop, stop, et cherche-moi la météo.",
        "Stop merci.",
        "Stop, au revoir.",
        "Nouvelle conversation avec Paul, note-le.",
        "On recommence l'exercice ?",
        // Held until what it erases is decided.
        "Oublie ça.",
        "Start a new conversation about cats.",
        "How do I start over in this game?",
        "Coupe ta voix et cherche-moi la météo.",
        "Réponds par écrit à Marie.",
        "Tais-toi pour de bon, s'il te plaît.",
        "Text only my brother.",
        "Mute your voice on the video.",
        "Reparle-moi de la recette.",
        "Remets ta voix à demain.",
        "Speak again to the manager.",
        "Voice on the radio.",
        "Arrête de me répondre en anglais.",
        "Ne réponds plus à ses mails.",
        "Stop answering emails from Paul.",
        "Stop responding to that thread.",
        "Es-tu là demain matin ?",
        "Tu es là pour m'aider ou pas ?",
        "Are you there yet?",
        // Longer than a command: for the model.
        "Je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes.",
        "Je t'ai dit de stopper et de plus me parler, au revoir.",
    ] {
        assert_eq!(DirectCommand::recognize(text), None, "{text}");
    }
}

#[test]
fn stop_said_several_times_or_with_its_other_phrases_is_one_interrupt() {
    for text in [
        "Stop stop.",
        "Stop, stop, stop !",
        "Stop. Stop.",
        "Jarvis, stop, Jarvis, stop.",
        "Stop, arrête.",
        "Arrête, arrête !",
        "Tais-toi, tais-toi.",
        "Stoppe, stop !",
        "Attends, attends, attends.",
        "Stop it, stop it!",
        "Wait, wait.",
        "Stop toi, stop toi !",
        "Chut, chut.",
        "Arrête-toi, tais-toi.",
        "Shut up, shut up!",
    ] {
        assert_eq!(DirectCommand::recognize(text), Some(Interrupt), "{text}");
    }
}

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
        "Supprime-les.",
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
    ] {
        assert_eq!(
            DirectCommand::recognize(text),
            Some(ConfirmStep(verb)),
            "{text}"
        );
    }
}

#[test]
fn a_no_said_twice_or_politely_is_one_no() {
    for text in ["Non, non.", "Euh, non.", "Non merci.", "Non, annule."] {
        assert_eq!(DirectCommand::recognize(text), Some(No), "{text}");
    }
}

#[test]
fn what_is_not_plainly_a_yes_confirms_nothing() {
    for text in [
        // What Jarvis's own question may leave in the microphone.
        "Supprime.",
        "Supprime, supprime.",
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

#[test]
fn no_phrase_belongs_to_two_commands() {
    let mut seen = HashSet::new();
    for (phrase, _) in SPLIT_PHRASES.iter() {
        assert!(seen.insert(phrase), "{phrase:?}");
    }
}

/// A phrase of any command and that command, in any case, its spaces
/// and hyphens swapped and its apostrophes in any form, as speech
/// recognition may write it.
fn command_phrase() -> impl Strategy<Value = (String, DirectCommand)> {
    phrase_of(|_| true)
}

/// A phrase of [`DirectCommand::Interrupt`], written as [`command_phrase`]
/// writes one.
fn interrupt_phrase() -> impl Strategy<Value = String> {
    phrase_of(|command| command == Interrupt).prop_map(|(phrase, _)| phrase)
}

/// A phrase of a command `wanted` keeps, written as [`command_phrase`]
/// says.
fn phrase_of(
    wanted: impl Fn(DirectCommand) -> bool,
) -> impl Strategy<Value = (String, DirectCommand)> {
    let phrases: Vec<_> = PHRASES
        .iter()
        .filter(|(command, _)| wanted(*command))
        .flat_map(|(command, phrases)| phrases.iter().map(|phrase| (*phrase, *command)))
        .collect();
    (
        select(phrases),
        prop::collection::vec(any::<bool>(), 16),
        prop::collection::vec(select(vec![" ", "-", "  ", " - "]), 4),
        prop::collection::vec(select(vec!['\'', '\u{2019}', '\u{2018}', '\u{2bc}']), 4),
    )
        .prop_map(|((phrase, command), upper, separators, apostrophes)| {
            let mut separators = separators.into_iter().cycle();
            let mut apostrophes = apostrophes.into_iter().cycle();
            let mut text = String::new();
            for (c, upper) in phrase.chars().zip(upper.into_iter().cycle()) {
                match c {
                    ' ' | '-' => text.extend(separators.next()),
                    '\'' => text.extend(apostrophes.next()),
                    c if upper => text.extend(c.to_uppercase()),
                    c => text.push(c),
                }
            }
            (text, command)
        })
}

/// Spaces and punctuation, as a transcript puts around words.
fn marks() -> impl Strategy<Value = String> {
    let mark = select(vec![
        " ", "\u{a0}", "\t", "\n", ".", ",", "!", "?", "…", "«", "»", "-", "'", "’", "\"",
    ]);
    prop::collection::vec(mark, 0..4).prop_map(|marks| marks.concat())
}

/// The name the user may say: « Jarvis », or nothing.
fn name() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        select(vec!["Jarvis", "jarvis", "JARVIS"]).prop_map(str::to_owned),
    ]
}

/// A word that turns a command into a request.
fn other_word() -> impl Strategy<Value = String> {
    "[a-zA-Zéàç]{1,8}".prop_filter("not part of a command", |word| {
        let word = words(word).concat();
        let said_with = (YES_COMPANIONS.iter().chain(&*NO_COMPANIONS))
            .chain(step_verb::PHRASES.iter().flat_map(|verb| &verb.beside));
        word != NAME
            && !HESITATIONS.contains(&word.as_str())
            && !(SPLIT_PHRASES.iter().map(|(phrase, _)| phrase))
                .chain(said_with)
                .any(|phrase| phrase.contains(&word))
    })
}

proptest! {
    #[test]
    fn interrupt_phrases_in_a_row_are_one_interrupt(
        phrases in prop::collection::vec(interrupt_phrase(), 1..4),
        names in prop::collection::vec(name(), 4),
        separators in prop::collection::vec(marks(), 4),
    ) {
        let mut text = String::new();
        for (phrase, (name, separator)) in phrases.iter().zip(names.iter().zip(&separators)) {
            for part in [name.as_str(), " ", phrase, separator, " "] {
                text.push_str(part);
            }
        }
        prop_assert_eq!(DirectCommand::recognize(&text), Some(Interrupt), "{:?}", text);
    }

    #[test]
    fn a_command_with_any_case_marks_and_name_is_recognized(
        before in marks(),
        first in name(),
        (phrase, command) in command_phrase(),
        last in name(),
        after in marks(),
    ) {
        let text = format!("{before}{first} {phrase} {last}{after}");
        prop_assert_eq!(DirectCommand::recognize(&text), Some(command), "{:?}", text);
    }

    #[test]
    fn a_command_with_another_word_goes_to_the_model(
        (phrase, _) in command_phrase(),
        word in other_word(),
        first in any::<bool>(),
        name in name(),
        separator in marks(),
    ) {
        let text = if first {
            format!("{name} {word}{separator} {phrase}")
        } else {
            format!("{name} {phrase}{separator} {word}")
        };
        prop_assert_eq!(DirectCommand::recognize(&text), None, "{:?}", text);
    }

    #[test]
    fn marks_around_any_text_change_nothing(
        before in marks(),
        text in any::<String>(),
        after in marks(),
    ) {
        let marked = format!("{before}{text}{after}");
        prop_assert_eq!(DirectCommand::recognize(&marked), DirectCommand::recognize(&text), "{:?}", marked);
    }
}

#[test]
fn a_pause_asked_with_a_few_more_words_is_a_pause() {
    for text in [
        "Laisse-moi tranquille, s'il te plaît.",
        "Jarvis, mets-toi en pause.",
        "Tais-toi un moment !",
    ] {
        assert_eq!(
            DirectCommand::recognize(text),
            Some(DirectCommand::Pause),
            "{text}"
        );
    }
}
