use super::super::super::claims::Watch;
use super::{Ended, StepEnd, StepText};

/// What a delta sends, `None` while it waits.
fn sent(step: &mut StepText, delta: &str) -> Option<String> {
    step.feed(delta)
}

/// Feeds `deltas` and returns what went out, the finish's part included.
fn play(mut step: StepText, deltas: &[&str], calls: bool) -> String {
    let mut out = String::new();
    for delta in deltas {
        out.extend(sent(&mut step, delta));
    }
    let end = if calls {
        StepEnd::Calls
    } else {
        StepEnd::Answer
    };
    let Ended::Kept { text, rest } = step.finish(end) else {
        panic!("cut at the end");
    };
    out.extend(rest);
    assert_eq!(text, deltas.concat(), "the model keeps its whole text");
    out
}

/// A first step of a turn that may still ask an answer again.
fn judged() -> StepText {
    StepText::of_step(false, false, Some(Watch::Any))
}

#[test]
fn a_step_before_any_tool_streams_as_it_comes() {
    let mut step = StepText::new(false);
    assert_eq!(sent(&mut step, "Je cherche").as_deref(), Some("Je cherche"));
    assert_eq!(
        sent(&mut step, " sur le web.").as_deref(),
        Some(" sur le web.")
    );
}

#[test]
fn a_step_after_a_tool_says_nothing_before_its_calls() {
    let out = play(
        StepText::new(true),
        &["Je n'ai rien trouvé, ", "je cherche encore."],
        true,
    );
    assert_eq!(out, "");
}

#[test]
fn a_step_after_a_tool_that_answers_says_it_whole() {
    let deltas = ["Il fait 12 degrés", " à Paris. Prends ", "une veste."];
    assert_eq!(play(StepText::new(true), &deltas, false), deltas.concat());
}

#[test]
fn a_step_after_a_tool_drops_what_waited_before_another_call() {
    let mut step = StepText::new(true);
    // No sentence closed yet: nothing went out, and the call drops it.
    assert_eq!(sent(&mut step, "Je regarde"), None);
    assert_eq!(
        step.finish(StepEnd::Calls),
        Ended::Kept {
            text: "Je regarde".to_owned(),
            rest: None,
        }
    );
}

#[test]
fn a_step_after_a_tool_goes_out_from_its_first_sentence() {
    let mut step = StepText::new(true);
    assert_eq!(sent(&mut step, "Il fait 12 degrés."), None);
    // The character after the sentence closes it: the answer streams from
    // there, so the first word after a tool waits one sentence, never the
    // whole answer (ENF-01).
    assert_eq!(
        sent(&mut step, " Prends").as_deref(),
        Some("Il fait 12 degrés. Prends")
    );
    assert_eq!(
        sent(&mut step, " une veste.").as_deref(),
        Some(" une veste.")
    );
}

#[test]
fn an_open_step_streams_everything() {
    let mut step = StepText::open();
    assert_eq!(
        sent(&mut step, "J'ai cherché").as_deref(),
        Some("J'ai cherché")
    );
}

#[test]
fn a_held_step_says_nothing_with_or_without_calls() {
    let deltas = ["Je m'arrête.", " Dis-moi si tu veux que je continue."];
    assert_eq!(play(StepText::held(), &deltas, false), "");
    assert_eq!(play(StepText::held(), &deltas, true), "");
}

#[test]
fn a_claim_with_no_call_is_cut_before_a_word_goes_out() {
    let mut step = judged();
    assert_eq!(step.feed("Je n'ai pas"), None);
    assert_eq!(step.feed(" accès à ton écran."), None);
    // The sentence closed: it claims an action, and the step waits for its end.
    assert_eq!(step.feed(" Désolé."), None);
    assert_eq!(step.finish(StepEnd::Answer), Ended::Cut);
}

#[test]
fn a_claim_followed_by_its_call_is_dropped_so_nothing_speaks_before_the_tool() {
    let mut step = judged();
    assert_eq!(step.feed("Je cherche sur le web."), None);
    assert_eq!(step.feed(" Un instant."), None);
    assert_eq!(
        step.finish(StepEnd::Calls),
        Ended::Kept {
            text: "Je cherche sur le web. Un instant.".to_owned(),
            rest: None,
        }
    );
}

#[test]
fn an_answer_that_cannot_begin_a_claim_streams_at_once() {
    let mut step = judged();
    assert_eq!(step.feed("Il fait").as_deref(), Some("Il fait"));
    assert_eq!(step.feed(" 12 degrés.").as_deref(), Some(" 12 degrés."));
}

#[test]
fn a_start_that_looks_like_a_claim_goes_out_once_it_proves_not_to_be() {
    let mut step = judged();
    assert_eq!(step.feed("Je"), None);
    assert_eq!(step.feed(" suis là").as_deref(), Some("Je suis là"));
}

#[test]
fn a_first_sentence_that_claims_nothing_goes_out_whole() {
    let mut step = judged();
    // « Je ne » may begin « je ne peux pas »: it waits for its sentence.
    assert_eq!(step.feed("Je ne"), None);
    assert_eq!(step.feed(". Oui").as_deref(), Some("Je ne. Oui"));
}

#[test]
fn a_short_answer_that_claims_an_action_is_cut_at_its_end() {
    let mut step = judged();
    assert_eq!(step.feed("Je m'arrête"), None);
    assert_eq!(step.finish(StepEnd::Answer), Ended::Cut);
}

#[test]
fn a_claim_cut_by_the_length_limit_keeps_its_text() {
    let mut step = judged();
    assert_eq!(step.feed("Je supprime"), None);
    assert_eq!(
        step.finish(StepEnd::Length),
        Ended::Kept {
            text: "Je supprime".to_owned(),
            rest: Some("Je supprime".to_owned()),
        }
    );
}

#[test]
fn a_past_tense_claim_with_adverb_is_cut_before_a_word_goes_out() {
    let mut step = judged();
    assert_eq!(step.feed("J'ai"), None);
    assert_eq!(step.feed(" donc"), None);
    assert_eq!(step.feed(" annulé le rendez-vous."), None);
    assert_eq!(step.finish(StepEnd::Answer), Ended::Cut);
}

#[test]
fn a_second_try_cuts_an_action_claim_and_streams_a_true_refusal() {
    let mut action = StepText::of_step(false, false, Some(Watch::ActionOnly));
    assert_eq!(action.feed("Je l'ai"), None);
    assert_eq!(action.feed(" donc annulé."), None);
    assert_eq!(action.finish(StepEnd::Answer), Ended::Cut);

    let mut refusal = StepText::of_step(false, false, Some(Watch::ActionOnly));
    assert_eq!(refusal.feed("Je"), None);
    // It waits for another sentence or the step's end: a call would drop it.
    assert_eq!(refusal.feed(" ne peux pas."), None);
    assert_eq!(
        refusal.finish(StepEnd::Answer),
        Ended::Kept {
            text: "Je ne peux pas.".to_owned(),
            rest: Some("Je ne peux pas.".to_owned()),
        }
    );
}

/// A step of a turn where every call succeeded.
fn after_success() -> StepText {
    StepText::new(true).after_success(true)
}

#[test]
fn an_announced_step_before_its_call_is_not_said() {
    let out = play(
        judged(),
        &["Je char", "ge les outils nécessaires…", " Un instant."],
        true,
    );
    assert_eq!(out, "");
}

#[test]
fn a_refusal_the_answer_proves_wrong_is_not_said_in_streaming() {
    let mut step = after_success();
    assert_eq!(step.feed("Je charge les outils nécessaires… "), None);
    assert_eq!(
        step.feed("Je n'ai pas accès aux deux derniers emails… "),
        None
    );
    assert_eq!(step.feed("Voici tes deux "), None);
    assert_eq!(step.feed("derniers emails :"), None);
    assert_eq!(
        step.feed("\n").as_deref(),
        Some("Voici tes deux derniers emails :\n")
    );
    assert_eq!(step.feed("1. Alex").as_deref(), Some("1. Alex"));
}

#[test]
fn a_refusal_the_answer_does_not_cover_is_said() {
    let deltas = [
        "Je n'ai pas accès à ton agenda. ",
        "Voici tes mails :\n",
        "1. Alex",
    ];
    assert_eq!(play(after_success(), &deltas, false), deltas.concat());
}

#[test]
fn a_refusal_is_said_when_a_call_did_not_succeed() {
    let deltas = [
        "Je n'ai pas accès à tes mails. ",
        "Voici les tiens :\n",
        "rien",
    ];
    assert_eq!(play(StepText::new(true), &deltas, false), deltas.concat());
    let deltas = ["Je n'ai pas accès à tes mails. Voici tes mails :"];
    assert_eq!(play(StepText::new(true), &deltas, false), deltas.concat());
}

#[test]
fn a_real_answer_or_refusal_is_said_whole() {
    for deltas in [
        &["Je vais bien, ", "merci."][..],
        &["Voici comment faire :\n", "ouvre le menu."],
        &["Je vais regarder."],
        &["Je charge les outils."],
        &["Je ne peux pas ", "faire ça."],
        &["Je n'ai pas accès à tes mails. ", "Connecte ton compte."],
        &["Un instant. ", "Je vais regarder."],
    ] {
        assert_eq!(play(after_success(), deltas, false), deltas.concat());
    }
}

#[test]
fn loading_tools_is_not_said_before_an_answer() {
    let deltas = ["Je charge les outils. ", "Il fait 12 degrés."];
    assert_eq!(play(after_success(), &deltas, false), "Il fait 12 degrés.");
}

#[test]
fn an_answer_cut_by_the_length_limit_keeps_its_opening() {
    let mut step = after_success();
    assert_eq!(step.feed("Je charge les outils. "), None);
    assert_eq!(
        step.finish(StepEnd::Length),
        Ended::Kept {
            text: "Je charge les outils. ".to_owned(),
            rest: Some("Je charge les outils. ".to_owned()),
        }
    );
}
