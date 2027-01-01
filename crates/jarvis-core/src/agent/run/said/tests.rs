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
fn an_open_step_streams_everything() {
    let mut step = StepText::open();
    assert_eq!(sent(&mut step, "Je cherche").as_deref(), Some("Je cherche"));
    assert_eq!(
        sent(&mut step, " sur le web.").as_deref(),
        Some(" sur le web.")
    );
}

#[test]
fn the_first_try_of_an_awaited_tool_says_its_text_only_ahead_of_a_call() {
    let deltas = ["Je m'arrête.", " Dis-moi si tu veux que je continue."];
    assert_eq!(play(StepText::held(), &deltas, false), "");
    assert_eq!(play(StepText::held(), &deltas, true), deltas.concat());
}

#[test]
fn the_second_try_says_its_text_once_it_ends() {
    let deltas = ["Je note ta réponse."];
    let mut step = StepText::until_ended();
    assert_eq!(sent(&mut step, deltas[0]), None);
    for calls in [false, true] {
        assert_eq!(play(StepText::until_ended(), &deltas, calls), deltas[0]);
    }
}
