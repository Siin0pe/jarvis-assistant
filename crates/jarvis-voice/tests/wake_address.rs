//! The call rule on sentences: a call is set apart by punctuation on both
//! sides, in French and English, written as a recognizer writes them
//! (punctuated, capitalized, the name in its spellings). Someone who speaks
//! of Jarvis in the room opens no turn (EF-25).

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
            "Euh, dis Jarvis, mets un minuteur de cinq minutes.",
            call("mets un minuteur de cinq minutes"),
        ),
        ("Hé Jarvis, éteins la lumière.", call("éteins la lumière")),
        ("OK Jarvis, la météo de demain.", call("la météo de demain")),
        (
            "Jarvis, note ça : acheter du pain.",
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
        ("Jarvis, tu peux m'aider ?", call("tu peux m'aider ?")),
        (
            "Jarvis, est-ce qu'il va pleuvoir ?",
            call("est-ce qu'il va pleuvoir ?"),
        ),
        (
            "Jarvis, tu sais quelle heure il est ?",
            call("tu sais quelle heure il est ?"),
        ),
        (
            "Jarvis, peut-on décaler la réunion ?",
            call("peut-on décaler la réunion ?"),
        ),
        (
            "Jarvis : quelle heure est-il ?",
            call("quelle heure est-il ?"),
        ),
        ("Jarvis ; stop.", call("stop")),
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
        ("Jarvis, tell me a joke.", call("tell me a joke")),
        ("What do you think, Jarvis?", call("What do you think?")),
        ("So, Jarvis, can you help me?", call("can you help me?")),
        ("Jarvis, can you help me?", call("can you help me?")),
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
        ("Il est tard ? Jarvis.", call("Il est tard ?")),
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
        ("J'ai vu M. Jarvis hier.", Addressing::NotACall),
    ]);
}

#[test]
fn calls_after_the_name_without_punctuation_open_nothing() {
    check(&[
        ("Jarvis quelle heure est-il ?", Addressing::NotACall),
        ("Jarvis tu peux m'aider ?", Addressing::NotACall),
        ("Jarvis est-ce qu'il va pleuvoir ?", Addressing::NotACall),
        ("Jarvis tu sais quelle heure il est ?", Addressing::NotACall),
        ("Jarvis peut-on décaler la réunion ?", Addressing::NotACall),
        ("Jarvis tell me a joke.", Addressing::NotACall),
        ("Jarvis can you help me?", Addressing::NotACall),
        ("Jarvis is it going to rain?", Addressing::NotACall),
        ("Jarvis never mind.", Addressing::NotACall),
        (
            "Jarvis en quelle année est né Napoléon ?",
            Addressing::NotACall,
        ),
        ("Jarvis y a-t-il du lait ?", Addressing::NotACall),
        (
            "Jarvis s'il te plaît mets un minuteur.",
            Addressing::NotACall,
        ),
        ("Hey Jarvis is the door locked?", Addressing::NotACall),
        ("Merci Jarvis.", Addressing::NotACall),
        ("Merci Jarvis. Bonne nuit.", Addressing::NotACall),
        ("Est-ce que Jarvis, tu peux m'aider ?", Addressing::NotACall),
        ("Travis qu'elle aurait-il", Addressing::NotACall),
        ("Travis what time is it?", Addressing::NotACall),
        ("Travis quelle heure est-il ?", Addressing::NotACall),
        ("Euh Garvis comment ça va ?", Addressing::NotACall),
    ]);
}

#[test]
fn french_mentions_open_nothing() {
    check(&[
        ("Jarvis a dit qu'il allait pleuvoir.", Addressing::NotACall),
        ("Jarvis est vraiment pratique.", Addressing::NotACall),
        ("J'en ai parlé à Jarvis.", Addressing::NotACall),
        ("Je l'ai fait avec Jarvis.", Addressing::NotACall),
        ("C'est ce que Jarvis m'a répondu.", Addressing::NotACall),
        (
            "Tu crois que Jarvis comprend le français ?",
            Addressing::NotACall,
        ),
        ("Demande à Jarvis.", Addressing::NotACall),
        ("Le micro de Jarvis ne marche plus.", Addressing::NotACall),
        ("Alors Jarvis ne répond plus.", Addressing::NotACall),
        ("Jarvis s'est planté hier soir.", Addressing::NotACall),
        (
            "Paul pense que Jarvis va remplacer Siri.",
            Addressing::NotACall,
        ),
        ("J'ai dit Jarvis, pas Gervais.", Addressing::NotACall),
    ]);
}

#[test]
fn english_mentions_open_nothing() {
    check(&[
        ("Jarvis said it would rain.", Addressing::NotACall),
        ("Jarvis is really handy.", Addressing::NotACall),
        ("I talked to Jarvis about it.", Addressing::NotACall),
        ("Just ask Jarvis.", Addressing::NotACall),
        ("Jarvis's voice is too loud.", Addressing::NotACall),
        ("I think Jarvis could help with that.", Addressing::NotACall),
        ("Have you tried the Jarvis app?", Addressing::NotACall),
        ("That's what Jarvis told me.", Addressing::NotACall),
        ("We were talking about Jarvis.", Addressing::NotACall),
        ("Jarvis doesn't understand me.", Addressing::NotACall),
        ("Jarvis can do that too.", Addressing::NotACall),
    ]);
}

#[test]
fn a_name_inside_a_sentence_without_punctuation_is_not_a_call() {
    check(&[
        ("Je pense Jarvis tu devrais essayer.", Addressing::NotACall),
        (
            "Franchement Jarvis c'est mieux que rien.",
            Addressing::NotACall,
        ),
        ("What do you think Jarvis about this?", Addressing::NotACall),
        ("I mean Jarvis kind of works.", Addressing::NotACall),
        (
            "Did you set up Jarvis on your laptop?",
            Addressing::NotACall,
        ),
        ("Tony built Jarvis in his lab.", Addressing::NotACall),
    ]);
}

#[test]
fn a_text_without_the_name_is_not_a_call() {
    check(&[
        // Words close to the name that are not it.
        ("J'arrive !", Addressing::NotACall),
        ("J'arrive, attends.", Addressing::NotACall),
        ("We sailed to Jervis Bay.", Addressing::NotACall),
        ("Jervis, what time is it?", Addressing::NotACall),
        ("Gervais, tu viens ?", Addressing::NotACall),
        ("Hey Travis.", Addressing::NotACall),
        ("Il fait beau.", Addressing::NotACall),
        ("", Addressing::NotACall),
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
        ("Tavis, éteins la lumière.", call("éteins la lumière")),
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
        ("Charvis est parti.", Addressing::NotACall),
        ("I met Tavis yesterday.", Addressing::NotACall),
        ("Tavis is coming over.", Addressing::NotACall),
        ("Travis called last night.", Addressing::NotACall),
        ("Travis Scott sort un album.", Addressing::NotACall),
        ("J'ai vu Travis, il va bien.", Addressing::NotACall),
        (
            "Demande à Travis quelle heure il est.",
            Addressing::NotACall,
        ),
        ("Davis, quelle heure est-il ?", Addressing::NotACall),
        // Alone in its sentence, but not the whole text.
        ("Travis. Il est parti.", Addressing::NotACall),
        // Said alone, a first name: only ch, sh, tch and p count alone.
        ("Travis", Addressing::NotACall),
        ("Travis ?", Addressing::NotACall),
        ("Tavis.", Addressing::NotACall),
        ("Drarvis.", Addressing::NotACall),
        ("Garvis.", Addressing::NotACall),
        ("Zarvis !", Addressing::NotACall),
        ("Il est parti. Parvis.", Addressing::NotACall),
        ("Parvis est loin.", Addressing::NotACall),
    ]);
}

#[test]
fn a_long_flow_of_speech_is_not_a_call() {
    let long = "et puis ".repeat(REQUEST_CHARS / 8 + 1);
    check(&[
        (
            &format!("{long}tu vois, Jarvis, ce que je veux dire ?"),
            Addressing::NotACall,
        ),
        // At the head of the sentence, a longer request passes.
        (&format!("Jarvis, {long}"), call(long.trim())),
    ]);
    let longer = "et puis ".repeat(REQUEST_CHARS_AT_HEAD / 8 + 1);
    check(&[(&format!("Jarvis, {longer}"), Addressing::NotACall)]);
}

#[test]
fn a_question_about_jarvis_counts_only_with_a_comma_after_the_name() {
    check(&[
        ("Jarvis a-t-il encore planté ?", Addressing::NotACall),
        ("Jarvis est-il allumé ?", Addressing::NotACall),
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
        ("Jarvis? What time is it?", call("What time is it?")),
        ("Jarvis… éteins la lumière.", call("éteins la lumière")),
    ]);
}

#[test]
fn a_call_after_a_text_that_is_not_one_in_the_same_transcript_counts() {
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
            Addressing::NotACall,
        ),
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
