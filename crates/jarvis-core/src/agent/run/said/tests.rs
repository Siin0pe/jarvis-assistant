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
    assert!(matches!(step.finish(StepEnd::Answer), Ended::Cut(_)));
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
    assert!(matches!(step.finish(StepEnd::Answer), Ended::Cut(_)));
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
    assert!(matches!(step.finish(StepEnd::Answer), Ended::Cut(_)));
}

#[test]
fn a_second_try_says_its_action_claim_at_its_end_and_streams_a_true_refusal() {
    let mut action = StepText::of_step(false, false, Some(Watch::ActionOnly));
    assert_eq!(action.feed("Je l'ai"), None);
    assert_eq!(action.feed(" donc annulé."), None);
    assert_eq!(
        action.finish(StepEnd::Answer),
        Ended::Kept {
            text: "Je l'ai donc annulé.".to_owned(),
            rest: Some("Je l'ai donc annulé.".to_owned()),
        }
    );

    let mut refusal = StepText::of_step(false, false, Some(Watch::ActionOnly));
    assert_eq!(refusal.feed("Je"), None);
    // A true refusal passes through once its sentence closes.
    assert_eq!(
        refusal.feed(" ne peux pas.").as_deref(),
        Some("Je ne peux pas.")
    );
    assert_eq!(
        refusal.finish(StepEnd::Answer),
        Ended::Kept {
            text: "Je ne peux pas.".to_owned(),
            rest: None,
        }
    );
}
