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
    let Ended { text, rest } = step.finish(end);
    out.extend(rest);
    assert_eq!(text, deltas.concat(), "the model keeps its whole text");
    out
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
        Ended {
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
