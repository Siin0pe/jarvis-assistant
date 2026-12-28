//! The follow-up rule on transcripts written as Nemotron writes them: a
//! video, a television and people in the room, against replies to Jarvis,
//! each with the cue the journal logs.

use proptest::prelude::*;

use super::*;

const WEATHER: Exchange<'static> = Exchange {
    request: "Quel temps fera-t-il demain à Lyon ?",
    answer: "Demain à Lyon, il fera 12 degrés avec de la pluie l'après-midi.",
};

const WEATHER_EN: Exchange<'static> = Exchange {
    request: "What's the weather tomorrow in London?",
    answer: "Tomorrow in London it will rain, around twelve degrees.",
};

#[test]
fn a_video_talking_to_its_audience_has_no_cue() {
    for said in [
        "Bonjour à tous et bienvenue dans cette nouvelle vidéo sur la cuisine japonaise.",
        "Aujourd'hui on va voir ensemble comment préparer des sushis maison facilement.",
        "N'oubliez pas de vous abonner et d'activer la cloche pour ne rien manquer.",
        "Le riz doit reposer une bonne demi-heure avant la cuisson.",
        "Et c'est là que l'équipe de France marque son deuxième but de la soirée.",
    ] {
        assert_eq!(
            FollowUp::read(said, Some(WEATHER)),
            FollowUp::Answers(Cue::None),
            "{said}"
        );
    }
    for said in [
        "Hey guys, welcome back to the channel, today we're looking at the new phone.",
        "Smash that like button and subscribe for more content like this.",
    ] {
        assert_eq!(
            FollowUp::read(said, Some(WEATHER_EN)),
            FollowUp::Answers(Cue::None),
            "{said}"
        );
    }
}

#[test]
fn a_flow_of_speech_is_no_reply_whatever_it_says() {
    let said = "Tu vois, demain à Lyon il pleuvra, et après-demain aussi, parce que la \
                dépression qui arrive de l'Atlantique va rester bloquée sur le Rhône toute la \
                semaine, alors pensez à prendre vos parapluies si vous sortez le soir.";
    assert!(said.chars().count() > FLOW_CHARS);
    assert_eq!(FollowUp::read(said, Some(WEATHER)), FollowUp::Flow);
    assert_eq!(FollowUp::read(said, None), FollowUp::Flow);
    let reply: String = "a".repeat(FLOW_CHARS);
    assert!(matches!(
        FollowUp::read(&reply, Some(WEATHER)),
        FollowUp::Answers(_)
    ));
}

#[test]
fn a_short_reply_answers() {
    for said in [
        "Et après-demain ?",
        "Oui, vas-y.",
        "Le deuxième.",
        "Dans dix minutes.",
        "Quelle heure est-il ?",
    ] {
        assert_eq!(
            FollowUp::read(said, Some(WEATHER)),
            FollowUp::Answers(Cue::Short),
            "{said}"
        );
    }
}

#[test]
fn a_reply_that_speaks_to_jarvis_answers() {
    for said in [
        "Tu peux me dire s'il faut prendre un manteau ?",
        "Et toi, qu'est-ce que tu en penses vraiment ?",
        "T'as une idée de ce qu'on pourrait faire ce soir ?",
        "Mets un rappel pour prendre un parapluie demain matin.",
        "Ok, alors lance la playlist de jazz du matin.",
        "Ouvre mon agenda de la semaine prochaine s'il te plaît.",
    ] {
        assert_eq!(
            FollowUp::read(said, Some(WEATHER)),
            FollowUp::Answers(Cue::SpeaksToJarvis),
            "{said}"
        );
    }
    for said in [
        "Can you check the forecast for the weekend as well?",
        "And then send it to Paul by mail.",
        "Find me a good restaurant near the station please.",
    ] {
        assert_eq!(
            FollowUp::read(said, Some(WEATHER_EN)),
            FollowUp::Answers(Cue::SpeaksToJarvis),
            "{said}"
        );
    }
}

#[test]
fn a_reply_that_takes_up_the_exchange_answers() {
    assert_eq!(
        FollowUp::read("Et à Paris, il fera combien de degrés ?", Some(WEATHER)),
        FollowUp::Answers(Cue::TakesUp)
    );
    assert_eq!(
        FollowUp::read(
            "Il pleuvra aussi à Lyon le lendemain ou pas de pluie ?",
            Some(WEATHER)
        ),
        FollowUp::Answers(Cue::TakesUp)
    );
    assert_eq!(
        FollowUp::read(
            "Will it be colder tomorrow evening than today?",
            Some(WEATHER_EN)
        ),
        FollowUp::Answers(Cue::TakesUp)
    );
}

#[test]
fn a_question_on_another_subject_answers_with_no_cue() {
    assert_eq!(
        FollowUp::read("C'est quoi la capitale de l'Australie ?", Some(WEATHER)),
        FollowUp::Answers(Cue::None)
    );
}

#[test]
fn only_common_words_shared_take_nothing_up() {
    let exchange = Exchange {
        request: "Comment faire une pâte à crêpes ?",
        answer: "Voilà comment faire : de la farine, des œufs et du lait.",
    };
    assert_eq!(
        FollowUp::read(
            "Voilà comment faire la différence entre les deux équipes.",
            Some(exchange)
        ),
        FollowUp::Answers(Cue::None)
    );
}

#[test]
fn without_an_exchange_a_reply_answers() {
    assert_eq!(
        FollowUp::read(
            "Bonjour à tous et bienvenue dans cette nouvelle vidéo sur la cuisine japonaise.",
            None
        ),
        FollowUp::Answers(Cue::NoExchange)
    );
}

/// Whether `said` holds only sounds, read with the words the rule reads:
/// folded, accents dropped, so « àh » is the sound « ah ».
fn sounds_only(said: &str) -> bool {
    words(said)
        .iter()
        .all(|word| lexicon::SOUNDS.contains(&word.as_str()))
}

#[test]
fn a_sound_written_with_an_accent_is_no_reply() {
    assert!(sounds_only("àh"));
    assert_eq!(FollowUp::read("àh", Some(WEATHER)), FollowUp::Empty);
    assert_eq!(FollowUp::read("Àh !", None), FollowUp::Empty);
}

proptest! {
    /// A transcript of a few words answers, whatever they are, once one of
    /// them is not a sound.
    #[test]
    fn any_few_words_answer(
        word in "[a-zéèàç]{1,12}".prop_filter("a word, not a sound", |w| !sounds_only(w)),
        others in proptest::collection::vec("[a-zéèàç]{1,12}", 0..REPLY_WORDS),
    ) {
        let said = std::iter::once(word).chain(others).collect::<Vec<_>>().join(" ");
        prop_assert_eq!(FollowUp::read(&said, Some(WEATHER)), FollowUp::Answers(Cue::Short));
    }

    /// Sounds alone are never a request.
    #[test]
    fn any_sounds_are_empty(
        said in proptest::collection::vec(
            proptest::sample::select(lexicon::SOUNDS.as_slice()),
            0..=8,
        ),
    ) {
        let said = said.join(", ");
        prop_assert_eq!(FollowUp::read(&said, Some(WEATHER)), FollowUp::Empty);
        prop_assert_eq!(FollowUp::read(&said, None), FollowUp::Empty);
    }

    /// Past the flow's length, nothing answers.
    #[test]
    fn any_flow_is_no_reply(said in "[a-zé ]{201,400}") {
        prop_assert_eq!(FollowUp::read(&said, Some(WEATHER)), FollowUp::Flow);
    }
}

#[test]
fn a_transcript_with_no_word_of_a_request_is_empty_in_any_window() {
    for said in [
        "",
        " ",
        "...",
        "Euh.",
        "Hmm, hmm.",
        "Euh... ah.",
        "Uh, um.",
        "Mh. Oh. Hein ?",
    ] {
        assert_eq!(
            FollowUp::read(said, Some(WEATHER)),
            FollowUp::Empty,
            "{said}"
        );
        assert_eq!(FollowUp::read(said, None), FollowUp::Empty, "{said}");
    }
}

#[test]
fn a_transcript_is_read_with_its_length() {
    let said = Said::read("Et à Paris, il fera combien de degrés ?", Some(WEATHER));
    assert_eq!(said.follow_up, FollowUp::Answers(Cue::TakesUp));
    assert_eq!((said.words, said.chars), (8, 39));
}

#[test]
fn a_short_word_that_answers_is_never_empty() {
    // « ok » may answer a question of Jarvis; a word with a sound is a word.
    for said in [
        "Ok.",
        "D'accord.",
        "Euh, oui.",
        "Bon, euh, Lyon.",
        "Hmm, et Paris ?",
    ] {
        assert_ne!(
            FollowUp::read(said, Some(WEATHER)),
            FollowUp::Empty,
            "{said}"
        );
        assert_eq!(
            FollowUp::read(said, None),
            FollowUp::Answers(Cue::NoExchange),
            "{said}"
        );
    }
}
