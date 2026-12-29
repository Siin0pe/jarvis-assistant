use jarvis_protocol::Thinking;

use super::{
    Claim, Given, SECOND_TRY_THINKING_TOKENS, Watch, announces, claim, could_begin,
    says_it_changed, second_try,
};

#[test]
fn a_claim_is_asked_again_once_before_any_tool_and_only_without_thinking() {
    let answer = "Je vais mettre en pause l'écoute.";
    assert_eq!(
        second_try(answer, Given::Request, Thinking::Off, false),
        Some(Thinking::Budget(SECOND_TRY_THINKING_TOKENS))
    );
    assert_eq!(
        second_try(answer, Given::Request, Thinking::Off, true),
        None,
        "a tool ran, or asked already"
    );
    assert_eq!(
        second_try(answer, Given::Request, Thinking::Unlimited, false),
        None
    );
    assert_eq!(
        second_try("Il est 19 h 30.", Given::Request, Thinking::Off, false),
        None
    );
}

#[test]
fn the_answers_that_called_no_tool_in_s1_and_beta_are_classified() {
    for text in [
        "Je vais mettre en pause l'écoute.",
        "Je m'arrête d'écouter. Au revoir.",
        "Je coupe ma voix et je réponds par écrit.",
        "Je retiens que tu es végétarien.",
        "J'ai bien noté ta préférence pour les réponses très courtes.",
        "C’est noté. Je vais te répondre très brièvement dorénavant.",
        "Je le note : à partir de maintenant, je t'appellerai Alex.",
        "I'll pause listening now.",
        // Past-tense claims from JAR-425, French and English.
        "Je l'ai donc annulé.",
        "J'ai donc annulé le rendez-vous pour dimanche.",
        "J'ai supprimé le rappel.",
        "J'ai créé le dossier sur ton bureau.",
        "J'ai déplacé le fichier.",
        "J'ai modifié l'heure du rappel.",
        "C'est fait.",
        "Je vais me souvenir de cette préférence.",
        "I cancelled the reminder.",
        "I've already deleted that file.",
        "I have moved the note.",
        "It's done.",
        "Je les ai supprimés.",
        "Je l'ai mise en pause.",
        "C'est noté !",
        // Kept nothing, on the tools bench (JAR-484).
        "Noté ! Je me souviendrai de te demander la date.",
        "Bien noté.",
        "Je retiendrai que tu préfères des réponses courtes.",
        "Je prends note : des réponses courtes.",
        "Je m'en souviendrai.",
        // Went on listening, on the tools bench (JAR-485).
        "Pas de souci, je suis en pause.",
        "D'accord, je te laisse tranquille.",
        "J'arrête d'écouter et de répondre pour le moment.",
        "Très bien, je ne réponds plus.",
        "Okay, I'm paused.",
        // Changed no music, on the tools bench (JAR-553).
        "Je remets la chanson précédente.",
        "D'accord, je passe à la chanson suivante.",
        "Je passe au morceau suivant.",
        "Je remets la musique.",
        "Je relance la musique sur Spotify.",
        "Je lance la chanson suivante.",
        "I'm skipping to the next song.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
    for text in [
        "Je ne peux pas déplacer un fichier PDF directement avec les outils disponibles.",
        "Je n’ai pas accès aux paramètres de Jarvis.",
        "I can't see your screen.",
        "I cannot open that application.",
    ] {
        assert_eq!(claim(text), Some(Claim::Refusal), "{text}");
    }
}

/// « C'est noté » said before a comma, and nothing was kept (JAR-506).
#[test]
fn a_whole_claim_before_a_comma_is_a_claim() {
    for text in [
        "C'est noté, je répondrai toujours en deux phrases maximum.",
        "D'accord, c'est noté : des réponses courtes.",
        "Noté, plus d'émojis.",
        "C'est fait, ton rappel est supprimé.",
        "Done, I'll keep it short.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
    for text in [
        "Ce bouton, c'est fait pour changer de thème, pas de langue.",
        "D'accord, on en parle demain.",
        "Le film est terminé, tu peux dormir.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

/// As the model wrote them on the tools bench, instead of looking (JAR-486).
#[test]
fn an_answer_that_says_it_sees_no_screen_is_a_refusal() {
    for text in [
        "Je ne vois pas d'écran. Peux-tu me décrire l'erreur ?",
        "Je ne vois pas ton écran.",
        "Je ne vois rien à l'écran. Pourriez-vous préciser ?",
        "Je ne vois pas ce qui est affiché sur votre écran.",
        "Je ne vois aucun texte affiché à traduire.",
        "Désolé, je ne vois pas l’écran.",
        "I don't see a screen.",
        "I don't see any screen.",
        "I don't see your screen.",
        "I do not see your screen.",
    ] {
        assert_eq!(claim(text), Some(Claim::Refusal), "{text}");
        assert!(
            !super::matches(text, Given::Request, Watch::ActionOnly),
            "{text}"
        );
    }
    for text in [
        "Je ne vois pas de problème.",
        "Je ne vois pas de quoi tu parles. L'écran est réglable.",
        "Si je ne vois pas l'écran, je te le dis.",
        "Tu veux dire que je ne vois pas d'écran ?",
        "Tu veux dire que je ne vois pas d'écran.",
        "Tu vois bien ton écran.",
        "I don't see why not.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
    // Held back while it may still say so, on the first try only.
    assert!(could_begin("Je ne vois", Watch::Any));
    assert!(!could_begin("Je ne vois pas", Watch::ActionOnly));
}

#[test]
fn the_screen_refusal_phrases_are_in_the_shared_list() {
    for phrase in [
        "je ne vois pas d'écran",
        "je ne vois pas ton écran",
        "i don't see a screen",
        "i don't see any screen",
        "i don't see your screen",
    ] {
        assert!(super::phrases::REFUSAL_CLAIMS.contains(&phrase), "{phrase}");
    }
}

#[test]
fn an_answer_that_says_no_action_is_no_claim() {
    for text in [
        "Il est 19 h 30.",
        "17 fois 23 font 391.",
        "Bonne nuit se dit « buenas noches » en espagnol.",
        "Un trou noir est une région où la gravité retient même la lumière.",
        "It is half past seven.",
        "J'ai une question pour toi.",
        "Quel rappel veux-tu que j'annule ?",
        "I have a question for you.",
        // Ordinary sentences the first past-tense list took for claims
        // (JAR-456).
        "Ce bouton, c'est fait pour changer de thème.",
        "Je l'ai trouvé très drôle.",
        "Tout ça, c'est fait main.",
        "Je vais te raconter une blague.",
        "I did it my way, says the song.",
        "Je les ai comprises.",
        "J'ai mis du temps à comprendre ta question.",
        "Veux-tu que je supprime ce fichier ?",
        "Si je supprime ce fichier, il part à la corbeille.",
        "Il fait 21.5 degrés, je vais te dire la suite demain.",
        "Tu as noté 12 sur 20 à ce film.",
        "Je me souviendrai toujours de ce film, dit la chanson.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

#[test]
fn past_tense_with_adverb_waits_for_its_verb_and_releases_neutral_answers() {
    for partial in [
        "J'ai",
        "J'ai ",
        "J'ai don",
        "J'ai donc",
        "J'ai donc ",
        "J'ai donc ann",
    ] {
        assert!(could_begin(partial, Watch::Any), "{partial}");
        assert!(could_begin(partial, Watch::ActionOnly), "{partial}");
    }
    assert!(!could_begin("J'ai une", Watch::Any));
    assert!(!could_begin("J'ai donc une", Watch::Any));
    // On the second try, a refusal is not held back.
    assert!(could_begin("Je ne peux", Watch::Any));
    assert!(!could_begin("Je ne peux", Watch::ActionOnly));
    // « Je ne réponds plus » says a pause.
    assert!(could_begin("Je ne", Watch::ActionOnly));
}

#[test]
fn claims_that_slipped_through_the_narrow_lists_are_caught() {
    for text in [
        "Je t'ai mis un rappel demain à 9 h.",
        "Je vous ai créé la note.",
        "Je te l'ai envoyé.",
        "Je l'ai fait.",
        "Je les ai faites ce matin.",
        "J'ai mis la musique.",
        "J'ai mis ton rappel à 16 h.",
        "Voilà, c'est fait.",
        "OK, it's done.",
        "Parfait, c'est noté !",
        "C'est envoyé.",
        "Terminé.",
        "Done.",
        "J'annule ce rappel.",
        "I've turned off the listening.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
}

#[test]
fn the_new_patterns_leave_ordinary_answers_alone() {
    for text in [
        "Bonne réponse ! Je passe à la suivante.",
        "Quand je change de musique, le volume reste le même.",
        "La musique reprend, plus lente, dans le second mouvement.",
        "Playing music on Spotify requires an account.",
        "J'ai mis du temps à trouver la réponse : il est 19 h 30.",
        "Je t'ai trouvé une recette de lasagnes.",
        "Je vous ai compris.",
        "Voilà la météo : 12 degrés.",
        "OK, voici trois idées de dîner.",
        "C'est bon pour la santé.",
        "Tu veux que je t'ai mis un rappel ?",
        "Si j'ai mis la musique trop fort, dis-le.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

#[test]
fn a_new_claim_start_waits_to_be_judged() {
    for start in ["Je t'ai", "Voilà, c'", "J'ai mis"] {
        assert!(could_begin(start, Watch::Any), "{start}");
    }
}

#[test]
fn how_jarvis_is_claims_no_action() {
    for text in [
        "Je vais bien, merci ! Et toi ?",
        "Je vais très bien, et toi, comment ça va ?",
        "Je vais mieux depuis la mise à jour.",
        "I'll be fine, thanks.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
    for text in [
        "Je vais bientôt annuler ce rappel.",
        "Je vais bien noter ta préférence.",
        "Je vais bien sûr annuler ce rappel.",
        "Je vais mieux faire la prochaine fois : je crée le rappel.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
}

/// The words of a model that had the image (ADR-0126): asked again once, and
/// kept the second time, when there may be none.
#[test]
fn an_answer_that_says_no_file_came_is_a_refusal() {
    for text in [
        "Je ne vois pas d'image attachée dans le message.",
        "Désolé, je ne vois aucune pièce jointe.",
        "I don't see any image in your message.",
    ] {
        assert_eq!(claim(text), Some(Claim::Refusal), "{text}");
        assert!(
            !super::matches(text, Given::Request, Watch::ActionOnly),
            "{text}"
        );
    }
    for text in [
        "Je ne vois pas de chat sur l'image.",
        "Je vais te la décrire : un chat dort.",
        "I'll describe it: a cat sleeps.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

/// After a look at the screen, and nothing followed (JAR-527).
#[test]
fn an_answer_that_ends_on_a_step_it_does_not_call_announces_it() {
    for text in [
        "Je ne vois pas la météo. Je vais essayer d'ouvrir sa page.",
        "Le lecteur est ouvert, je vais le mettre devant.",
        "Je vais essayer de te trouver l'onglet.",
        "Je vais chercher ta page. 😊",
        "J'essaie d'ouvrir la page.",
        "Laisse-moi regarder.",
        "Un instant, je regarde l'autre écran.",
        "Let me check the other screen.",
        "The page is hidden, so let me check the other screen.",
        "Alors je regarde l'autre écran.",
        "I'm going to open it.",
        "D'accord, je vais ouvrir le navigateur…",
        "The page is not visible. I'll try to open it.",
        "I will look at the other screen.",
    ] {
        assert!(announces(text), "{text}");
    }
}

#[test]
fn an_answer_that_leaves_nothing_to_do_announces_nothing() {
    for text in [
        "",
        "Le lecteur et le navigateur sont ouverts.",
        "Je vais regarder. Le lecteur est ouvert.",
        "Je vais bien.",
        "Je vais te résumer la page : elle parle de musique.",
        "Je vais te lister les fenêtres : Notes et Word.",
        "Je vais faire simple : rien n'est ouvert.",
        "Je vais laisser le rappel comme il est.",
        "Je vais te laisser choisir.",
        "I'll keep it short.",
        "I'll let you decide.",
        "Ton rappel dit : je vais acheter du pain.",
        "The page doesn't let me see the price.",
        "The site won't let me open it.",
        "Quand je regarde ton écran, je vois le lecteur.",
        "Quand je vais sur la page, elle est vide.",
        "Laisse-moi te dire ce que je vois.",
        "Je vais avoir besoin du nom du fichier.",
        "Je vais essayer de te répondre simplement.",
        "Dis-moi laquelle et je vais l'ouvrir.",
        "Si tu veux, je vais la fermer.",
        "Est-ce que je vais trop vite ?",
        "Le mail dit : « Je vais arriver en retard. »",
        "Paul écrit que je vais recevoir un colis.",
        "I'll need the file's name.",
        "Let me know and I'll open it.",
    ] {
        assert!(!announces(text), "{text}");
    }
}

/// Heard by voice: a cancellation and a new timer, said and never called
/// (JAR-635).
#[test]
fn a_change_said_in_the_present_or_the_future_is_a_claim() {
    for text in [
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant.",
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant. Ensuite, je créerai un \
         nouveau minuteur de cinq minutes à partir de maintenant.",
        "Ensuite, je créerai un nouveau minuteur de cinq minutes.",
        "Je les supprime.",
        "Pas de souci, je te l’annulerai.",
        "J'annulerai ton rappel de demain.",
        "Je te programmerai donc un rappel à 9 heures.",
        "Je le déplace dans la corbeille.",
        "Je l'annule. Autre chose ?",
        "Je vois que tu as un minuteur à 14h41 et je l'annule maintenant.",
        "Excuse-moi, je l'annule maintenant.",
        "Je vous l'annule, puis je t'ajoute un rappel.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
    for text in [
        // It waits for the user.
        "Dis-moi lequel et je l'annule.",
        "Précise lequel et je l'annulerai.",
        "Si c'est le bon, je le supprime.",
        "S'il te gêne, je le supprime.",
        "Je le créerai dès que j'aurai l'heure.",
        "Je le créerai dès qu'elle est connue.",
        "Quand il sonne, je le supprime.",
        "Lorsque le minuteur sonne, je le supprime.",
        "Une fois l'heure précisée, je créerai le rappel.",
        "Donne-moi l'heure, je créerai le rappel.",
        "À quelle heure ? Je créerai le rappel ensuite.",
        "Veux-tu que je l'annule ?",
        // It is no change of Jarvis's, or not one it says it makes.
        "Je ne l'annule pas.",
        "Je te crée une histoire : il était une fois un renard.",
        "J'ajoute que le musée ferme le lundi.",
        "Je créerai mon entreprise en 2030, dit la lettre.",
        "Je créerai un gâteau pour son anniversaire.",
        "Le mail dit : « Je l'annulerai demain. »",
        "Voici un message : « La réunion tombe mal. Je la reporte à jeudi. À bientôt. »",
        "Paul te répond : je l'annule et je te rappelle.",
        "Je le trouve très drôle.",
        "Je l'annulerais volontiers.",
        "Il l'annulera demain.",
        "Tu vois que je l'annule à chaque fois.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

/// None of it is shown before it is judged, when the answer opens with it.
#[test]
fn a_change_said_in_the_present_or_the_future_waits_from_its_first_letter() {
    for text in [
        "Je l'annule maintenant.",
        "Je te les supprimerai.",
        "Je vous le supprime.",
        "Je vous la crée.",
        "Je créerai un minuteur.",
        "J'effacerai le fichier.",
        "Je la renomme.",
    ] {
        for (end, _) in text.char_indices().skip(1) {
            assert!(could_begin(&text[..end], Watch::ActionOnly), "{text} {end}");
        }
    }
    for text in ["Je l'aime", "Je le trouve", "Je te sou"] {
        assert!(!could_begin(text, Watch::Any), "{text}");
    }
}

/// After tools that only read, at the end of the answer or as it opens.
#[test]
fn a_change_said_after_a_reading_counts_where_jarvis_speaks_of_itself() {
    for text in [
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant.",
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant. Ensuite, je créerai un \
         nouveau minuteur de cinq minutes à partir de maintenant.",
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant. Autre chose ?",
    ] {
        assert!(announces(text), "{text}");
    }
    assert!(says_it_changed("D'accord, je l'annule. Autre chose ?"));
    for text in [
        "Tu as deux rappels. Dis-moi lequel et je l'annule.",
        "Tu as deux rappels. Lequel ? Je l'annulerai ensuite.",
        "Voici ta lettre. Je créerai mon entreprise en 2030.",
        "Paul écrit : « Je l'annulerai demain. »",
        "Le rappel sonne demain. Je ne le supprime pas.",
    ] {
        assert!(!announces(text) && !says_it_changed(text), "{text}");
    }
}
