//! The call rule on sentences: calls, mentions and doubts, in
//! French and English, written as a recognizer writes them (punctuated,
//! capitalized, the name in its spellings). Someone who speaks of Jarvis in
//! the room opens no turn (EF-25).

use jarvis_voice::{Addressing, REQUEST_CHARS, REQUEST_CHARS_AT_HEAD};

fn call(request: &str) -> Addressing {
    Addressing::Call {
        request: request.to_owned(),
    }
}

/// Checks every case, and lists every one that fails, not only the first.
fn check(cases: &[(&str, Addressing)]) {
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(text, expected)| {
            let got = Addressing::read(text);
            (&got != expected).then(|| format!("{text:?}: expected {expected:?}, got {got:?}"))
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn french_calls_give_their_request() {
    check(&[
        (
            "Jarvis, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        (
            "Jarvis quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        (
            "Euh, dis Jarvis, mets un minuteur de cinq minutes.",
            call("mets un minuteur de cinq minutes"),
        ),
        ("Hé Jarvis, éteins la lumière.", call("éteins la lumière")),
        ("OK Jarvis, la météo de demain.", call("la météo de demain")),
        (
            "Jarvis note ça : acheter du pain.",
            call("note ça : acheter du pain"),
        ),
        (
            "Qu'est-ce que tu en penses, Jarvis ?",
            call("Qu'est-ce que tu en penses ?"),
        ),
        (
            "Et toi, Jarvis, tu en dis quoi ?",
            call("Et toi tu en dis quoi ?"),
        ),
        (
            "Est-ce que Jarvis, tu peux m'aider ?",
            call("Est-ce que tu peux m'aider ?"),
        ),
        ("Jarvis, tu peux m'aider ?", call("tu peux m'aider ?")),
        (
            "Jarvis est-ce qu'il va pleuvoir ?",
            call("est-ce qu'il va pleuvoir ?"),
        ),
        (
            "Jarvis tu sais quelle heure il est ?",
            call("tu sais quelle heure il est ?"),
        ),
        (
            "Jarvis peut-on décaler la réunion ?",
            call("peut-on décaler la réunion ?"),
        ),
        ("Merci Jarvis.", call("Merci")),
    ]);
}

#[test]
fn english_calls_give_their_request() {
    check(&[
        ("Jarvis, what time is it?", call("what time is it?")),
        (
            "Hey Jarvis, set a timer for five minutes.",
            call("set a timer for five minutes"),
        ),
        (
            "Hey, Jarvis! Turn off the lights.",
            call("Turn off the lights"),
        ),
        (
            "OK Jarvis, what's the weather tomorrow?",
            call("what's the weather tomorrow?"),
        ),
        ("Jarvis tell me a joke.", call("tell me a joke")),
        ("What do you think, Jarvis?", call("What do you think?")),
        ("So, Jarvis, can you help me?", call("can you help me?")),
        ("Jarvis, can you help me?", call("can you help me?")),
        ("Jarvis can you help me?", call("can you help me?")),
        ("Jarvis is it going to rain?", call("is it going to rain?")),
        (
            "Excuse me Jarvis, where is my phone?",
            call("where is my phone?"),
        ),
        ("Thank you, Jarvis.", call("Thank you")),
    ]);
}

#[test]
fn a_request_said_before_the_name_joins_the_call() {
    check(&[
        (
            "Quelle heure est-il ? Jarvis.",
            call("Quelle heure est-il ?"),
        ),
        (
            "Quelle heure est-il, Jarvis ?",
            call("Quelle heure est-il ?"),
        ),
        (
            "Tu peux baisser le son, Jarvis ?",
            call("Tu peux baisser le son ?"),
        ),
        ("What time is it? Jarvis.", call("What time is it?")),
        (
            "Can you turn it down, Jarvis?",
            call("Can you turn it down?"),
        ),
        (
            "Remind me to call Paul tomorrow, Jarvis.",
            call("Remind me to call Paul tomorrow"),
        ),
    ]);
}

#[test]
fn the_name_alone_waits_for_the_next_utterance() {
    check(&[
        ("Jarvis.", call("")),
        ("Jarvis ?", call("")),
        ("Hey Jarvis.", call("")),
        ("Dis, Jarvis ?", call("")),
        ("Hé Jarvisse !", call("")),
        ("OK Jarvis?", call("")),
    ]);
}

#[test]
fn an_answer_or_a_greeting_before_the_name_is_the_request() {
    check(&[
        ("Oui Jarvis.", call("Oui")),
        ("Non, Jarvis.", call("Non")),
        ("Yes Jarvis.", call("Yes")),
        // Every spelling of « oui » and « non » the short answers know.
        ("Ouais Jarvis.", call("Ouais")),
        ("Nah Jarvis.", call("Nah")),
        ("Ouais Jarvis, vas-y.", call("vas-y")),
        ("Bonjour Jarvis.", call("Bonjour")),
        ("Good morning, Jarvis.", call("Good morning")),
        // Something follows the name: that is the request.
        ("Oui Jarvis, vas-y.", call("vas-y")),
        ("Bonjour Jarvis, quoi de neuf ?", call("quoi de neuf ?")),
    ]);
}

#[test]
fn the_sentence_of_the_name_is_cut_from_the_one_before() {
    check(&[
        (
            "On en reparlera demain. Jarvis, éteins la lumière.",
            call("éteins la lumière"),
        ),
        (
            "We'll talk later. Jarvis, play some music.",
            call("play some music"),
        ),
        // An initial does not end a sentence: « M. » is not cut off.
        ("J'ai vu M. Jarvis hier.", Addressing::Doubt),
    ]);
}

#[test]
fn french_mentions_open_nothing() {
    check(&[
        ("Jarvis a dit qu'il allait pleuvoir.", Addressing::Mention),
        ("Jarvis est vraiment pratique.", Addressing::Mention),
        ("J'en ai parlé à Jarvis.", Addressing::Mention),
        ("Je l'ai fait avec Jarvis.", Addressing::Mention),
        ("C'est ce que Jarvis m'a répondu.", Addressing::Mention),
        (
            "Tu crois que Jarvis comprend le français ?",
            Addressing::Mention,
        ),
        ("Demande à Jarvis.", Addressing::Mention),
        ("Le micro de Jarvis ne marche plus.", Addressing::Mention),
        ("Alors Jarvis ne répond plus.", Addressing::Mention),
        ("Jarvis s'est planté hier soir.", Addressing::Mention),
        (
            "Paul pense que Jarvis va remplacer Siri.",
            Addressing::Mention,
        ),
        ("J'ai dit Jarvis, pas Gervais.", Addressing::Mention),
    ]);
}

#[test]
fn english_mentions_open_nothing() {
    check(&[
        ("Jarvis said it would rain.", Addressing::Mention),
        ("Jarvis is really handy.", Addressing::Mention),
        ("I talked to Jarvis about it.", Addressing::Mention),
        ("Just ask Jarvis.", Addressing::Mention),
        ("Jarvis's voice is too loud.", Addressing::Mention),
        ("I think Jarvis could help with that.", Addressing::Mention),
        ("Have you tried the Jarvis app?", Addressing::Mention),
        ("That's what Jarvis told me.", Addressing::Mention),
        ("We were talking about Jarvis.", Addressing::Mention),
        ("Jarvis doesn't understand me.", Addressing::Mention),
        ("Jarvis can do that too.", Addressing::Mention),
    ]);
}

#[test]
fn a_name_inside_a_sentence_without_commas_is_a_doubt() {
    check(&[
        ("Je pense Jarvis tu devrais essayer.", Addressing::Doubt),
        (
            "Franchement Jarvis c'est mieux que rien.",
            Addressing::Doubt,
        ),
        ("What do you think Jarvis about this?", Addressing::Doubt),
        ("I mean Jarvis kind of works.", Addressing::Doubt),
        ("Did you set up Jarvis on your laptop?", Addressing::Doubt),
        ("Tony built Jarvis in his lab.", Addressing::Doubt),
    ]);
}

#[test]
fn a_text_without_the_name_is_a_doubt() {
    check(&[
        // Words close to the name that are not it.
        ("J'arrive !", Addressing::Doubt),
        ("J'arrive, attends.", Addressing::Doubt),
        ("We sailed to Jervis Bay.", Addressing::Doubt),
        ("Jervis, what time is it?", Addressing::Doubt),
        ("Gervais, tu viens ?", Addressing::Doubt),
        ("Hey Travis.", Addressing::Doubt),
        ("Il fait beau.", Addressing::Doubt),
        ("", Addressing::Doubt),
    ]);
}

#[test]
fn spellings_of_the_name_count() {
    check(&[
        (
            "Jarvisse, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        (
            "Dis Jarvi, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        ("JARVIS, stop.", call("stop")),
        ("Heyjarvis, what time is it?", call("what time is it?")),
        ("Okjarvis, la météo.", call("la météo")),
        // The spellings Nemotron writes.
        (
            "Javis, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        (
            "J'arvis, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        (
            "J\u{2019}arvis, mets de la musique.",
            call("mets de la musique"),
        ),
        (
            "J'avvis, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        ("Jardis, éteins la lumière.", call("éteins la lumière")),
        ("Jarvist, éteins la lumière.", call("éteins la lumière")),
        ("Jarves, what time is it?", call("what time is it?")),
        ("J'arvice, éteins la lumière.", call("éteins la lumière")),
        ("J'arviste, éteins la lumière.", call("éteins la lumière")),
        ("Non, J'arvis.", call("Non")),
        // A half-heard spelling, where a call stands.
        ("Hey Charvis, play some music.", call("play some music")),
        (
            "Travis, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        ("Travis qu'elle aurait-il", call("qu'elle aurait-il")),
        ("Travis what time is it?", call("what time is it?")),
        ("Tavis, éteins la lumière.", call("éteins la lumière")),
        ("Euh Garvis comment ça va ?", call("comment ça va ?")),
        ("Travis, are you there?", call("are you there?")),
        (
            "Parvis, quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        ("Chavez, éteins la lumière.", call("éteins la lumière")),
        // A half-heard spelling with a first sound that counts said alone,
        // the whole text.
        ("Charvis.", call("")),
        ("Shavis", call("")),
        ("Tchavis ?", call("")),
        ("Parvis !", call("")),
        ("Chavez…", call("")),
    ]);
}

#[test]
fn half_heard_spellings_count_only_where_a_call_stands() {
    check(&[
        // Real names elsewhere: no comma after them, or not first.
        ("Charvis est parti.", Addressing::Doubt),
        ("I met Tavis yesterday.", Addressing::Doubt),
        ("Tavis is coming over.", Addressing::Doubt),
        ("Travis called last night.", Addressing::Doubt),
        ("Travis Scott sort un album.", Addressing::Doubt),
        ("J'ai vu Travis, il va bien.", Addressing::Doubt),
        ("Demande à Travis quelle heure il est.", Addressing::Doubt),
        ("Davis, quelle heure est-il ?", Addressing::Doubt),
        // Alone in its sentence, but not the whole text.
        ("Travis. Il est parti.", Addressing::Doubt),
        // Said alone, a first name: only ch, sh, tch and p count alone.
        ("Travis", Addressing::Doubt),
        ("Travis ?", Addressing::Doubt),
        ("Tavis.", Addressing::Doubt),
        ("Drarvis.", Addressing::Doubt),
        ("Garvis.", Addressing::Doubt),
        ("Zarvis !", Addressing::Doubt),
        ("Il est parti. Parvis.", Addressing::Doubt),
        ("Parvis est loin.", Addressing::Doubt),
    ]);
}

#[test]
fn a_long_flow_of_speech_is_a_doubt() {
    let long = "et puis ".repeat(REQUEST_CHARS / 8 + 1);
    check(&[
        (
            &format!("{long}tu vois, Jarvis, ce que je veux dire ?"),
            Addressing::Doubt,
        ),
        // At the head of the sentence, a longer request passes.
        (&format!("Jarvis, {long}"), call(long.trim())),
    ]);
    let longer = "et puis ".repeat(REQUEST_CHARS_AT_HEAD / 8 + 1);
    check(&[(&format!("Jarvis, {longer}"), Addressing::Doubt)]);
}

#[test]
fn second_person_counts_only_as_the_subject_after_the_verb() {
    check(&[
        ("Jarvis doesn't understand you.", Addressing::Mention),
        ("Jarvis a dit que tu devais partir.", Addressing::Mention),
        ("Jarvis can you hear me?", call("can you hear me?")),
    ]);
}

#[test]
fn a_question_about_jarvis_with_il_is_a_mention() {
    // « il » repeats Jarvis: the question is about him.
    check(&[
        ("Jarvis a-t-il encore planté ?", Addressing::Mention),
        ("Jarvis est-il allumé ?", Addressing::Mention),
        (
            "Jarvis, a-t-il plu cette nuit ?",
            call("a-t-il plu cette nuit ?"),
        ),
    ]);
}

#[test]
fn a_name_that_ends_its_sentence_ends_the_call_even_with_more_after() {
    check(&[
        (
            "What do you think, Jarvis? Tell me.",
            call("What do you think? Tell me"),
        ),
        ("Merci Jarvis. Bonne nuit.", call("Merci. Bonne nuit")),
        ("Jarvis? What time is it?", call("What time is it?")),
        ("Jarvis… éteins la lumière.", call("éteins la lumière")),
    ]);
}

#[test]
fn a_call_after_a_mention_in_the_same_transcript_counts() {
    check(&[
        (
            "Demande à Jarvis. Jarvis, éteins la lumière.",
            call("éteins la lumière"),
        ),
        (
            "Ask Jarvis. Jarvis, what time is it?",
            call("what time is it?"),
        ),
        (
            "Jarvis a dit oui. Et Jarvis va le faire.",
            Addressing::Mention,
        ),
    ]);
}

#[test]
fn a_request_after_the_name_needs_no_comma() {
    check(&[
        (
            "Hey Jarvis is the door locked?",
            call("is the door locked?"),
        ),
        ("Jarvis never mind.", call("never mind")),
        (
            "Jarvis en quelle année est né Napoléon ?",
            call("en quelle année est né Napoléon ?"),
        ),
        ("Jarvis y a-t-il du lait ?", call("y a-t-il du lait ?")),
    ]);
}

#[test]
fn a_sentence_ending_on_a_quote_or_a_unit_is_cut_off() {
    check(&[
        (
            "Il a dit « oui ». Jarvis, éteins la lumière.",
            call("éteins la lumière"),
        ),
        (
            "On part à 5 h. Jarvis, éteins la lumière.",
            call("éteins la lumière"),
        ),
        (
            "On en reparlera. Javis, éteins la lumière.",
            call("éteins la lumière"),
        ),
    ]);
}

#[test]
fn a_call_whose_next_word_looks_like_a_sentence_about_him_is_heard() {
    check(&[
        (
            "Jarvis s'il te plaît mets un minuteur.",
            call("s'il te plaît mets un minuteur"),
        ),
        (
            "Jarvis s'il vous plaît, la météo.",
            call("s'il vous plaît, la météo"),
        ),
        (
            "Jarvis n'oublie pas d'appeler Paul.",
            call("n'oublie pas d'appeler Paul"),
        ),
        ("Jarvis ne dis rien.", call("ne dis rien")),
        ("Jarvis m'entends-tu ?", call("m'entends-tu ?")),
        ("Jarvis m'entends ?", call("m'entends ?")),
        ("Jarvis m'as-tu compris ?", call("m'as-tu compris ?")),
        (
            "Jarvis à midi rappelle-moi le pain.",
            call("à midi rappelle-moi le pain"),
        ),
        // The same « à », its accent written apart.
        (
            "Jarvis a\u{300} midi rappelle-moi le pain.",
            call("a\u{300} midi rappelle-moi le pain"),
        ),
        // An order, a question, « -moi » or the second person after « à ».
        (
            "Jarvis à huit heures allume le chauffage.",
            call("à huit heures allume le chauffage"),
        ),
        (
            "Jarvis à quelle heure part le train ?",
            call("à quelle heure part le train ?"),
        ),
        (
            "Jarvis à sept heures réveille-moi.",
            call("à sept heures réveille-moi"),
        ),
        (
            "Jarvis à ce soir je te laisse.",
            call("à ce soir je te laisse"),
        ),
    ]);
}

#[test]
fn a_sentence_about_him_stays_a_mention_with_the_same_first_word() {
    check(&[
        ("Jarvis a dit n'importe quoi.", Addressing::Mention),
        ("Jarvis A dit oui.", Addressing::Mention),
        ("Jarvis s'est trompé.", Addressing::Mention),
        ("Jarvis s'il est allumé répond.", Addressing::Mention),
        ("Jarvis n'a rien compris.", Addressing::Mention),
        ("Jarvis ne lance plus rien.", Addressing::Mention),
        ("Jarvis m'a répondu.", Addressing::Mention),
        ("Jarvis m'entend mal.", Addressing::Mention),
        ("Jarvis m'a-t-il entendu ?", Addressing::Mention),
        ("Jarvis à la maison marche très bien.", Addressing::Mention),
        ("Jarvis à côté d'Alexa c'est mieux.", Addressing::Mention),
        ("Jarvis à côté de moi c'est un génie.", Addressing::Mention),
        ("Jarvis n'oublie jamais rien.", Addressing::Mention),
        ("Jarvis n'oublie-t-il jamais rien ?", Addressing::Mention),
        (
            "Est-ce que Jarvis n'oublie pas les anniversaires ?",
            Addressing::Mention,
        ),
    ]);
}
