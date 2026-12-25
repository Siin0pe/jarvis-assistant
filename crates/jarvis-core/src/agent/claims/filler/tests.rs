use super::{Opening, may_open, may_present, opening};

#[test]
fn an_announcement_and_a_refusal_open_an_answer() {
    for sentence in [
        "Je charge les outils nécessaires…",
        "Alors, je vais charger mes outils.",
        "Let me load the tools.",
    ] {
        assert_eq!(opening(sentence), Some(Opening::LoadingTools), "{sentence}");
    }
    for sentence in [
        "Un instant.",
        "Je récupère tes mails.",
        "Ok, je vais regarder.",
    ] {
        assert_eq!(opening(sentence), Some(Opening::Announcement), "{sentence}");
    }
    assert_eq!(opening("Je ne peux pas faire ça."), Some(Opening::Refusal));
    assert_eq!(
        opening("Je n'ai pas accès aux deux derniers emails…"),
        Some(Opening::NoAccess(vec![
            "deu".to_owned(),
            "dernier".to_owned(),
            "email".to_owned()
        ]))
    );
}

#[test]
fn a_sentence_that_tells_something_opens_nothing() {
    for sentence in [
        "Il fait 12 degrés.",
        "Je vais bien, merci.",
        "Je vais te raconter une blague.",
        "Je vais devoir attendre.",
        "Je vais l'ouvrir si tu veux.",
        "Je vais l'ouvrir ?",
        "Je vais faire simple : c'est non.",
        "Je vais essayer, mais ton agenda reste fermé.",
        "I'll say it isn't there.",
        "But I'll skip the private calendar.",
        "Je vais seulement te montrer les cinq premiers.",
        "Je vais uniquement lire les titres.",
        "Je vais tout lire sauf les brouillons.",
        "Je vais tout lire hormis les brouillons.",
        "Je vais tout lire, excepté les brouillons.",
        "Je vais tout lire à part les brouillons.",
        "Je vais tout lire à l'exception des brouillons.",
        "Je vais répondre sans ton agenda.",
        "I'll only show the first five.",
        "I'll read all except the drafts.",
        "I'll answer without your calendar.",
        "Je chargeais ton fichier.",
        "Voici comment faire :",
    ] {
        assert_eq!(opening(sentence), None, "{sentence}");
    }
}

#[test]
fn an_announcement_that_names_a_tool_loads_none() {
    let sentence = "Je vais te prévenir, l'outil météo donne les relevés d'hier.";
    assert_eq!(opening(sentence), Some(Opening::Announcement));
}

#[test]
fn only_what_the_answer_covers_gives_way_to_it() {
    let given = "Voici tes deux derniers emails :";
    let no_access = opening("Je n'ai pas accès aux deux derniers emails.");
    assert!(no_access.is_some_and(|refusal| refusal.gives_way_to(given)));
    let other = opening("Je n'ai pas accès à ton agenda.");
    assert!(other.is_some_and(|refusal| {
        !refusal.gives_way_to(given)
            && !refusal.gives_way_to("Voici les mails qui parlent de ton agenda :")
            && !refusal.gives_way_to("Voici les mails de ton agenda :")
            && !refusal.gives_way_to("Voici les mails mentionnant ton agenda :")
    }));
    assert!(Opening::Announcement.gives_way_to(given));
    for next in [
        "Voici comment faire :",
        "Voici tes deux derniers emails.",
        "Voici les emails que je n'ai pas pu lire :",
    ] {
        assert!(!Opening::Announcement.gives_way_to(next), "{next}");
    }
    assert!(!Opening::Refusal.gives_way_to(given));
}

#[test]
fn a_start_waits_only_while_it_may_open() {
    for start in [
        "",
        "Je",
        "Alors",
        "Alors, je va",
        "Je charge les",
        "Un inst",
    ] {
        assert!(may_open(start), "{start}");
    }
    for start in [
        "Il",
        "Je cherche",
        "Je suis",
        "Je vais bien",
        "Je chargeais",
    ] {
        assert!(!may_open(start), "{start}");
    }
    assert!(may_present("Voi"));
    assert!(may_present("Voilà tes"));
    assert!(!may_present("Vois"));
}
