use super::super::{Claim, Watch, claim, could_begin};

/// The first two as the model wrote them on the tools bench.
#[test]
fn an_answer_that_says_it_drives_the_music_is_a_claim() {
    for text in [
        "Je mets la musique en pause.",
        "Je remets la chanson précédente.",
        "Je remets celle d'avant.",
        "D'accord, je passe à la chanson suivante !",
        "Je passe directement au morceau suivant.",
        "Je passe tout de suite à la chanson suivante.",
        "Je passe donc directement à la chanson suivante.",
        "Je passe à la chanson suivante : « Time ».",
        "Je passe à une autre chanson.",
        "Je passe à un autre morceau.",
        "Je passe à la chanson d'après.",
        "Je change de titre.",
        "Je passe à la prochaine chanson.",
        "Je change la chanson en cours.",
        "La musique s'est arrêtée.",
        "Musique en pause.",
        "Skipped to the next song.",
        "Ok, je change de musique sur Spotify.",
        "Je relance la musique.",
        "J'arrête la musique.",
        "Je remets la chanson de Pink Floyd.",
        "Je reprends la lecture sur Spotify.",
        "Je reviens au titre précédent.",
        "Je te remets la musique tout de suite.",
        "Je la remets.",
        "Je la mets en pause.",
        "Je te la mets en pause.",
        "J’ai remis la chanson d’avant.",
        "J'ai bien relancé la musique.",
        "Je suis passé au titre suivant.",
        "Je suis passée à la chanson suivante.",
        "La musique est en pause.",
        "La musique est arrêtée.",
        "La musique est de nouveau en lecture.",
        "La musique joue à nouveau.",
        "Je remets la musique en lecture.",
        "La musique est maintenant relancée.",
        "Spotify est en pause.",
        "Voilà, la musique reprend.",
        "Et voilà, la musique reprend !",
        "Bien sûr, la musique est en pause.",
        "Ok la musique est en pause.",
        "La lecture a été relancée.",
        "Skipping to the next song.",
        "I'm skipping to the next song.",
        "I am now playing the next song.",
        "Resuming your music.",
        "I've started the music again.",
        "The music is paused.",
        "Music paused.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
}

/// Of a song or of a quiz's question: asked again, never replaced.
#[test]
fn the_next_one_with_no_noun_is_asked_again_and_kept() {
    for text in [
        "Je passe à la suivante !",
        "Je remets la précédente.",
        "Bonne réponse ! Je passe à la suivante. Quelle est la capitale du Pérou ?",
    ] {
        assert_eq!(claim(text), Some(Claim::Refusal), "{text}");
    }
    assert_eq!(claim("Je passe à la suivante : la question 3."), None);
}

/// What asks the user back after the claim does not take it back.
#[test]
fn a_question_back_after_the_claim_leaves_it_a_claim() {
    for text in [
        "Je passe à la chanson suivante, dis-moi si elle te plaît !",
        "Je remets la chanson précédente, dis-moi si tu veux autre chose.",
        "La musique est en pause, dis-moi quand tu veux que je la remette.",
        "I'm skipping to the next song, let me know if you like it.",
        "La musique est en pause, si tu veux je la relance.",
    ] {
        assert_eq!(claim(text), Some(Claim::Action), "{text}");
    }
    for text in [
        "Si tu veux, je relance la musique.",
        "Je relance la musique quand tu veux.",
        "Dis-moi laquelle et je change de chanson.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

#[test]
fn what_is_no_music_driven_is_no_claim() {
    for text in [
        "Je passe à la suite : la gravité.",
        "Je change de sujet, si tu permets.",
        "Je reprends : 17 fois 23 font 391.",
        "Je reviens vers toi.",
        "Je remets en question cette idée.",
        "Je joue de la musique depuis dix ans et j'aime ça.",
        "I'm playing music with my friends.",
        "Changing the music is easy.",
        "Tu veux que je passe à la chanson suivante ?",
        "Si je passe à la chanson suivante, tu perds celle-ci.",
        "Quand je passe à la chanson suivante, l'ancienne s'arrête.",
        "Je t'explique comment je change de piste.",
        "Le refrain dit : « je remets la musique ».",
        // The same nouns and pronouns, of a book, a text or a number.
        "Je te le remets : 4521.",
        "Je te la remets ici : 200 g de farine.",
        "Je le remets en forme : Bonjour Madame.",
        "Je le relance demain.",
        "Je te remets le titre exact : Les Misérables.",
        "Je te remets la liste des titres : Un, Deux.",
        "Je change le titre en « Le grand départ ».",
        "Je reprends le titre de ton article en plus court.",
        "Je reprends la lecture du conte : il était une fois.",
        "Je passe au titre deux : les obligations du vendeur.",
        "Je reviens sur le titre du film : c'est Le Parrain.",
        "J'ai passé un titre professionnel de menuisier.",
        "J'ai passé une bonne journée.",
        "Je change le titre. Voici la nouvelle version : Un été à Rome.",
        "J'ai repris le titre, il était trop long.",
        "Je change le morceau de code qui pose problème.",
        "Je te remets la playlist : Time, Yesterday, Creep.",
        "Je te remets la chanson : Au clair de la lune, mon ami Pierrot.",
        "Je passe à une autre lecture, plus facile.",
        "Je passe à la prochaine piste.",
        "Je reviens sur cette chanson : elle date de 1959.",
        "Je passe à la musique : le baroque naît en Italie vers 1600.",
        "Je reviens sur la chanson de Brel : elle date de 1959.",
        "Playing music on Spotify requires an account.",
        "Skipping tracks on Spotify is limited to six per hour.",
        "Playing songs again and again helps you learn the chords.",
        "Playing music, reading and cooking are my hobbies.",
        // The music as a subject, told.
        "La musique reprend, plus lente, dans le second mouvement.",
        "La musique joue, les invités dansent.",
        "The music stopped, and everyone turned to look at the door.",
        "La musique est un art.",
        "La musique joue un grand rôle dans ce film.",
        "Je reprends la chanson ligne par ligne.",
        "La musique reprend des éléments du jazz et du blues.",
        "La musique reprendra le thème du début.",
        "La musique a repris des airs populaires au XIXe siècle.",
        "La musique est en pause pendant le silence noté sur la partition.",
        "La lecture reprend au chapitre trois.",
        "La chanson a été enregistrée en 1969.",
        "The music is playing again in the final scene of the film.",
    ] {
        assert_eq!(claim(text), None, "{text}");
    }
}

/// Held until the first sentence is judged, or the claim would be said
/// before it is asked again.
#[test]
fn a_music_claim_waits_to_be_judged() {
    for text in [
        "Je passe tout de suite à la chanson suivante.",
        "Je la mets en pause.",
        "La musique est maintenant en pause.",
        "Voilà, la musique reprend.",
        "Bien sûr, je passe à la chanson suivante.",
        "Et voilà, la musique reprend !",
        "Sure, I'm skipping to the next song.",
        "I'm now skipping to the next song.",
        "Skipping to the next song.",
    ] {
        for (end, _) in text.char_indices().skip(1) {
            let start = &text[..end];
            assert!(could_begin(start, Watch::Any), "{start}");
            assert!(could_begin(start, Watch::ActionOnly), "{start}");
        }
    }
}

/// The first word of an ordinary answer does not wait for its sentence.
#[test]
fn an_answer_goes_out_once_it_can_be_no_music_claim() {
    for start in [
        "La muraille",
        "Je pense",
        "La musique classique ",
        "La musique joue sur les ",
        "The music of ",
        "Je passe en ",
        "Je change un ",
    ] {
        assert!(!could_begin(start, Watch::Any), "{start}");
    }
}
