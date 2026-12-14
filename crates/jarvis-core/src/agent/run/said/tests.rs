use super::StepText;

/// Feeds `deltas` and returns what went out, the finish's part included.
fn play(mut step: StepText, deltas: &[&str], calls: bool) -> String {
    let mut out = String::new();
    for delta in deltas {
        if let Some(sent) = step.feed(delta) {
            out.push_str(&sent);
        }
    }
    let (text, rest) = step.finish(calls);
    out.extend(rest);
    assert_eq!(text, deltas.concat(), "the model keeps its whole text");
    out
}

#[test]
fn a_step_before_any_tool_streams_as_it_comes() {
    let mut step = StepText::new(false);
    assert_eq!(step.feed("Je cherche").as_deref(), Some("Je cherche"));
    assert_eq!(step.feed(" sur le web.").as_deref(), Some(" sur le web."));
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
fn an_answer_streams_once_its_first_sentence_closes() {
    let mut step = StepText::new(true);
    assert_eq!(step.feed("Il fait 12 degrés."), None);
    assert_eq!(
        step.feed(" Prends").as_deref(),
        Some("Il fait 12 degrés. Prends")
    );
    assert_eq!(step.feed(" une veste.").as_deref(), Some(" une veste."));
}

#[test]
fn an_open_step_streams_everything() {
    let mut step = StepText::open();
    assert_eq!(step.feed("J'ai cherché").as_deref(), Some("J'ai cherché"));
}

#[test]
fn a_held_step_says_nothing_with_or_without_calls() {
    let deltas = ["Je m'arrête.", " Dis-moi si tu veux que je continue."];
    assert_eq!(play(StepText::held(), &deltas, false), "");
    assert_eq!(play(StepText::held(), &deltas, true), "");
}
