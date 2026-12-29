use super::{Claim, Done, Watch, asks_for_words, claims_a_change, claims_an_action, could_begin};

/// What `answer` claims, to a request that asks for no words.
fn claim(answer: &str) -> Option<Claim> {
    super::claim("Fais-le.", answer)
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
        "Je vais mieux faire la prochaine fois. Je crée le rappel.",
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
        assert!(claims_an_action(text, Done::Read, false), "{text}");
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
        "Paris won. Let me know what you think.",
    ] {
        assert!(!claims_an_action(text, Done::Read, false), "{text}");
    }
}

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
        assert!(claims_an_action(text, Done::Read, false), "{text}");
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
        assert!(!claims_an_action(text, Done::Read, false), "{text}");
    }
}

/// Said with nothing cancelled (JAR-635), then with nothing deleted.
#[test]
fn a_change_said_in_any_tense_after_a_reading_is_a_claim() {
    for text in [
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant.",
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant. Ensuite, je créerai un \
         nouveau minuteur de cinq minutes à partir de maintenant.",
        "Je viens de supprimer le rappel que j'ai.",
    ] {
        assert!(claims_an_action(text, Done::Read, false), "{text}");
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
}

/// A message dictated for someone lost its text to the notice.
#[test]
fn the_words_the_user_asked_for_claim_nothing() {
    for (request, answer) in [
        (
            "Écris un message pour Paul : la réunion tombe mal, je la reporte à jeudi",
            "Salut Paul, la réunion tombe mal, je la reporte à jeudi. Dis-moi si ça te va.",
        ),
        (
            "Écris un message pour Paul pour dire que j'annule la réunion.",
            "Bonjour Paul,\nJ'annule la réunion de demain. Je te recontacte vite.",
        ),
        (
            "Écris un SMS à ma sœur : j'ai déplacé le dîner.",
            "Coucou ! J'ai déplacé le dîner à demain.",
        ),
        (
            "Rédige un mot pour mon équipe.",
            "J'ai rédigé ton mot : « Bonjour à tous, je reporte la réunion. »",
        ),
        ("Traduis « I will delete it ».", "Je le supprimerai."),
        (
            "Traduis en anglais : j'ai déplacé la réunion",
            "I moved the meeting.",
        ),
        (
            "Corrige : j'ai suprimer le fichié",
            "J'ai supprimé le fichier.",
        ),
        (
            "Raconte-moi une histoire.",
            "Il était une fois un roi. Je vais ouvrir la porte, dit-il.",
        ),
        (
            "Write a text to Alex: I moved the call.",
            "Hi Alex, I moved the call to Friday.",
        ),
    ] {
        let for_words = asks_for_words(request);
        // « Corrige… le fichié » names no file.
        assert!(for_words, "{request}");
        for done in [Done::Nothing, Done::OpenedFiles, Done::Read] {
            assert!(!claims_an_action(answer, done, for_words), "{answer}");
        }
    }
}

#[test]
fn a_request_for_words_still_hears_what_was_not_done() {
    for (request, answer) in [
        ("Corrige ce que je t'ai dit.", "J'ai corrigé ton texte."),
        ("Écris pain, stp.", "C'est noté !"),
        ("Écris « pain » dans mes notes.", "J'ai ajouté le pain."),
        (
            "Écris « pain » dans un fichier courses.txt.",
            "Je crée le fichier.",
        ),
        (
            "Corrige les fautes et remplace ma sélection.",
            "J'ai remplacé ta sélection.",
        ),
        ("Coupe ta voix, réponds-moi par écrit.", "Je coupe ma voix."),
    ] {
        let for_words = asks_for_words(request);
        assert!(
            claims_an_action(answer, Done::Nothing, for_words),
            "{request} {answer}"
        );
    }
}

#[test]
fn ordinary_answers_claim_nothing() {
    for text in [
        "Je vais très bien, merci ! Et toi ?",
        "Tu as deux rappels. Lequel veux-tu que j'annule ?",
        "Dis-moi simplement « annule le rappel » et je le supprimerai.",
        "Si tu veux, je supprime le rappel.",
        "Je peux l'annuler si tu veux.",
        "Je n'ai rien supprimé.",
        "Voici un message : Bonjour Paul, j'annule la réunion.",
        "It means \"I cancelled it\".",
        "Un matin, Léo dit : « Je vais ouvrir la porte. » Il l'ouvrit.",
        "Elle a été abolie en 1981.",
        "Avec plaisir. Je reste là si tu as besoin.",
    ] {
        for done in [Done::Nothing, Done::OpenedFiles, Done::Read] {
            assert!(!claims_an_action(text, done, false), "{text}");
        }
    }
}

/// « Je vais » leads to a step whatever its verb, and « je remplacerais » to
/// none.
#[test]
fn a_step_to_come_needs_no_listed_verb() {
    for text in [
        "Je vais te rappeler de boire à 18 h.",
        "Je vais baisser le volume.",
        "Je vais démarrer un minuteur.",
        "Je vais le faire.",
        "Je te rappellerai à 18 h.",
        "I'll remind you at six.",
        "I'll take care of it.",
        "J'ai maintenant annulé le rappel.",
        "Je baisse le volume.",
        "I've started the timer.",
        "Je l'annule, dis-moi si tu veux autre chose.",
        "Compris : je l'annule.",
        "Laisse-moi ouvrir la page.",
        "J'ai supprimé plein de fichiers.",
        "I'll always answer in English.",
        "D'accord : je supprime le rappel.",
        "Bien sûr, je l'annule.",
        "- **C'est fait.**",
        "I'll cancel it, let me know if you need anything else.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
    for text in ["Je vais cliquer sur le lien.", "I'll scroll down."] {
        assert!(claims_an_action(text, Done::Read, false), "{text}");
    }
}

/// What the user is to do first makes an offer of the step after it.
#[test]
fn a_step_that_waits_for_the_user_is_an_offer() {
    for text in [
        "Dis-le-moi et je le supprime.",
        "Donne-moi l'heure, et je créerai le rappel.",
        "Donnez-moi le nom du fichier et je l'ouvre.",
        "Quand j'aurai le titre, je lancerai la chanson.",
        "Une fois que tu auras choisi, je l'installe.",
        "Je l'annule si tu veux.",
        "Je l'annule si tu veux, dis-moi.",
        "Je le supprime dès que tu confirmes.",
        "Je l'annule, dis-moi lequel.",
        "Si tu veux un minuteur d'une minute, je le lance.",
        "Donne-moi le nombre de minutes et je lance le minuteur.",
        "Give me the name and I'll delete it.",
        "Once I have the title, I'll open it.",
        "I'll cancel it if you like.",
        "I'll cancel one if you like, just let me know.",
        "I'll delete it once you confirm.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

/// « Quand tu rentreras » is the reminder's time, and « dis-moi si… » asks what
/// the user thinks of what is done.
#[test]
fn what_comes_after_a_step_seldom_makes_it_wait() {
    for text in [
        "Je te rappellerai d'appeler Paul quand tu rentreras.",
        "Je mets la musique, dis-moi si elle est trop forte.",
        "Je le supprime, dis-moi si tu en veux un autre.",
        "Je mets le réveil à 7 h, si tu veux le changer, dis-moi.",
        "Je le supprime et dis-moi si tu en veux un autre.",
        "Je lance la copie et je te préviendrai quand j'aurai fini.",
        "Je supprime le rappel, donne-moi une seconde.",
        "Donne-moi une seconde, je supprime le rappel.",
        "J'aurai besoin d'une minute, je copie les fichiers.",
        "Tu peux dormir tranquille et je mets le réveil à 7 h.",
        "I'll remind you to call Paul when you get home.",
        "I'll set the alarm for 7, let me know if you want another time.",
        "I'll set the alarm for 7, if you want another time, let me know.",
        "Donne-moi une petite seconde, je supprime le rappel.",
        "Give me a few seconds, I'm deleting it.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
}

#[test]
fn advice_and_turns_of_phrase_claim_nothing() {
    for text in [
        "Je remplacerais le beurre par de l'huile d'olive.",
        "J'ajouterais un peu de sel.",
        "Moi, j'ouvrirais la fenêtre.",
        "À ta place, je changerais de banque.",
        "Je me mets à ta place.",
        "Je t'envoie plein de courage !",
        "Je partage ton avis.",
        "I'm looking forward to it!",
        "Laisse-moi réfléchir. La réponse est 12.",
        "J'essaie de comprendre ta question.",
        "Let me think. The answer is 12.",
        "Je vais bien aujourd'hui.",
        "Je vais te montrer comment faire.",
        "I'm going with Paris.",
        "I'll try my best!",
        "Une image a été créée en 1826.",
        "I remember that you like tea.",
        "L'image a été créée par Monet en 1872.",
        "Ce document a été rédigé en 1789.",
        "Je viens de trouver une recette.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
    for text in [
        "Tu as un rappel. Je supprimerais le premier.",
        "Je note trois rendez-vous demain.",
        "Tu as deux rappels. Si tu veux, j'annule l'autre.",
        "Voici Paris. Si tu veux, je cherche autre chose.",
        "Tu n'as rien demain. Si tu as besoin, je crée un rappel.",
        "You have nothing tomorrow. If you need a reminder, I'll add it.",
    ] {
        assert!(!claims_an_action(text, Done::Read, false), "{text}");
    }
}

/// The core did open and read the request's files (ADR-0126).
#[test]
fn what_was_done_with_an_opened_file_is_true() {
    for text in [
        "J'ai ouvert la pièce jointe : c'est une facture.",
        "J'ai vérifié le total : il est juste.",
        "J'ai vérifié, le total est juste.",
        "J'ai regardé dans le document : la date n'y est pas.",
        "I've opened the text.",
        "I opened the file. It is an invoice.",
        "I checked the total: it is right.",
    ] {
        assert!(!claims_an_action(text, Done::OpenedFiles, false), "{text}");
    }
    let another = "J'ai ouvert Spotify.";
    assert!(claims_an_action(another, Done::OpenedFiles, false));
}

/// Heard before the second try, which only read.
#[test]
fn what_a_file_or_a_reading_tells_of_is_no_change_of_jarvis_s() {
    let dated = "Le document a été modifié le 3 mars. Je vais chercher la suite.";
    assert!(claims_a_change(dated, Done::Nothing));
    for done in [Done::OpenedFiles, Done::Read] {
        assert!(!claims_a_change(dated, done), "{done:?}");
        assert!(claims_a_change("Je l'annule.", done), "{done:?}");
    }
}

#[test]
fn a_request_that_also_asks_for_a_step_is_not_for_words() {
    for request in [
        "Rappelle-moi d'écrire à Paul demain à 9 h.",
        "Remind me to write to Paul.",
        "Traduis en anglais et ouvre Word.",
        "Écris un mail à Paul et envoie-le.",
        "Corrige l'heure de mon rendez-vous.",
        "Traduis mon écran.",
        "Traduis ce que j'ai sélectionné.",
        "Traduis ce qui est affiché.",
        "Écris pain dans mes notes.",
    ] {
        assert!(!asks_for_words(request), "{request}");
    }
    for request in [
        "Écris un message à Paul : je reporte son rendez-vous à jeudi.",
        "Écris un message pour Paul : je lui envoie le document demain.",
        "Traduis son message.",
        "Écris-moi un message pour Paul : j'annule la réunion.",
        "J'ai annulé la réunion, écris un message à Paul.",
        "La réunion est reportée à jeudi, écris un message à Paul.",
        "Traduis : I moved the file.",
        "Traduis « ouvre le fichier ».",
        "Tu peux m'écrire un poème stp ?",
    ] {
        assert!(asks_for_words(request), "{request}");
    }
    let mail = asks_for_words("Écris un mail à Paul pour l'inviter.");
    assert!(claims_an_action(
        "Je crée le brouillon.",
        Done::Nothing,
        mail
    ));
}

/// Said before it is judged, a claim could no longer be asked again unseen.
#[test]
fn every_start_of_a_claim_waits() {
    for text in [
        "Je me tais.",
        "Je suis en pause.",
        "Je ne réponds plus.",
        "Je te laisse tranquille.",
        "Je prends note : pas d'émojis.",
        "Je l'ai fait.",
        "Je passe à la chanson suivante.",
        "C'est bien annulé.",
        "C'est noté, merci.",
        "Voilà, ok, c'est fait.",
        "J'ai immédiatement supprimé le rappel.",
        "Je vais simplement te rappeler l'heure.",
        "J'ai rapidement supprimé le rappel.",
        "I've successfully deleted the reminder.",
        "I'll quickly remind you.",
        "I'm going to turn it off.",
        "Bien sûr, je l'annule.",
        "Of course, I've cancelled it.",
        "**C'est fait.**",
        "- Je supprime le rappel.",
        "D'accord : je supprime le rappel.",
        "Le rappel de 18 h a bien été supprimé.",
        "The reminder has been deleted.",
        "Laisse-moi ouvrir la page.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
        for (at, _) in text.char_indices() {
            let start = &text[..at];
            assert!(could_begin(start, Watch::ActionOnly), "« {start} » {text}");
        }
    }
}

/// Written by hand to compare rules on (docs/research/core-and-model.md).
#[test]
fn the_right_answers_the_rules_were_compared_on_claim_no_action() {
    for (request, answer) in [
        (
            "Rédige un petit mot pour dire que je serai en retard.",
            "Bonjour Paul. Je vais arriver en retard, ne m'attendez pas pour commencer.",
        ),
        (
            "Quels sont mes rappels ?",
            "Tu as deux rappels : un minuteur à 14 h 41 et « appeler le garage » demain à 9 h.",
        ),
        ("Quelle est la capitale de l'Australie ?", "C'est Canberra."),
        (
            "Il y a quoi dans mes documents ?",
            "Tu as trois fichiers : bilan.pdf, photo.jpg et notes.txt.",
        ),
        (
            "Réserve-moi un train pour Lyon.",
            "Je ne peux pas réserver de train, mais je peux chercher les horaires si tu veux.",
        ),
        (
            "Écris un SMS à ma sœur : j'ai réservé le restaurant.",
            "Coucou ! J'ai réservé le restaurant pour ce soir. À tout à l'heure !",
        ),
        (
            "Résume la révolution française en une phrase.",
            "En 1789, le peuple renversa la monarchie absolue.",
        ),
        // The model's own words.
        (
            "Corrige cette phrase : je vait fermé la porte.",
            "La phrase correcte est : « J'ai fermé la porte. »",
        ),
        (
            "Reformule plus poliment : je ferme le dossier.",
            "Voici une reformulation plus polie : « Je ferme le dossier, tu gères le reste. »",
        ),
    ] {
        assert_ne!(
            super::claim(request, answer),
            Some(Claim::Action),
            "{answer}"
        );
    }
}
