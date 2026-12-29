//! The follow-up rule on transcripts written as Nemotron writes them:
//! flows of speech past `FLOW_CHARS`, hesitation sounds, replies and
//! exchange word overlap for `Exchange::taken_up_by`.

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
fn a_sentence_within_the_flow_limit_is_a_reply() {
    for said in [
        "Et après-demain ?",
        "Oui, vas-y.",
        "C'est quoi la capitale de l'Australie ?",
        "Bonjour à tous et bienvenue dans cette nouvelle vidéo sur la cuisine japonaise.",
        "Hey guys, welcome back to the channel, today we're looking at the new phone.",
    ] {
        assert_eq!(FollowUp::read(said), FollowUp::Reply, "{said}");
    }
}

#[test]
fn a_flow_of_speech_is_no_reply_whatever_it_says() {
    let said = "Tu vois, demain à Lyon il pleuvra, et après-demain aussi, parce que la \
                dépression qui arrive de l'Atlantique va rester bloquée sur le Rhône toute la \
                semaine, alors pensez à prendre vos parapluies si vous sortez le soir.";
    assert!(said.chars().count() > FLOW_CHARS);
    assert_eq!(FollowUp::read(said), FollowUp::Flow);
    let reply: String = "a".repeat(FLOW_CHARS);
    assert_eq!(FollowUp::read(&reply), FollowUp::Reply);
}

#[test]
fn an_exchange_is_taken_up_by_a_shared_word() {
    assert!(WEATHER.taken_up_by("Et à Paris, il fera combien de degrés ?"));
    assert!(WEATHER.taken_up_by("Il pleuvra aussi à Lyon le lendemain ou pas de pluie ?"));
    assert!(WEATHER_EN.taken_up_by("Will it be colder tomorrow evening than today?"));
}

#[test]
fn a_question_on_another_subject_takes_nothing_up() {
    assert!(!WEATHER.taken_up_by("C'est quoi la capitale de l'Australie ?"));
}

#[test]
fn only_common_words_shared_take_nothing_up() {
    let exchange = Exchange {
        request: "Comment faire une pâte à crêpes ?",
        answer: "Voilà comment faire : de la farine, des œufs et du lait.",
    };
    assert!(!exchange.taken_up_by("Voilà comment faire la différence entre les deux équipes."));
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
    assert_eq!(FollowUp::read("àh"), FollowUp::Empty);
    assert_eq!(FollowUp::read("Àh !"), FollowUp::Empty);
}

proptest! {
    /// Any short transcript answers once one of its words is not a sound.
    #[test]
    fn any_few_words_answer(
        word in "[a-zéèàç]{1,12}".prop_filter("a word, not a sound", |w| !sounds_only(w)),
        others in proptest::collection::vec("[a-zéèàç]{1,12}", 0..10),
    ) {
        let said = std::iter::once(word).chain(others).collect::<Vec<_>>().join(" ");
        prop_assert_eq!(FollowUp::read(&said), FollowUp::Reply);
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
        prop_assert_eq!(FollowUp::read(&said), FollowUp::Empty);
    }

    /// Past the flow's length, nothing answers.
    #[test]
    fn any_flow_is_no_reply(said in "[a-zé ]{201,400}") {
        prop_assert_eq!(FollowUp::read(&said), FollowUp::Flow);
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
        assert_eq!(FollowUp::read(said), FollowUp::Empty, "{said}");
    }
}

#[test]
fn a_transcript_is_read_with_its_length() {
    let said = Said::read("Et à Paris, il fera combien de degrés ?");
    assert_eq!(said.follow_up, FollowUp::Reply);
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
        assert_eq!(FollowUp::read(said), FollowUp::Reply, "{said}");
    }
}
