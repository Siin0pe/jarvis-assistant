//! An answer that says it acts and calls no tool is asked again once, with a
//! short thinking (JAR-317): only before any tool ran, and only without the
//! user's thinking mode.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{EngineEvent, Thinking, TurnStatus};

/// The thinking of each request the model got.
fn thinking_of(model: &fakes::MockChatModel) -> Vec<Thinking> {
    model
        .requests()
        .iter()
        .map(|request| request.thinking)
        .collect()
}

/// The tools the turn ran, in order.
fn used(events: &[EngineEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolUse(call) => Some(call.tool.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_claimed_action_with_no_call_is_asked_again_once_with_a_short_thinking() {
    let model = fakes::model(vec![
        says(&["Je vais mettre en pause l'écoute."]),
        calls(&[("listen.pause", "{}")]),
        says(&["Au revoir."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Laisse-moi tranquille un moment.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["listen.pause"]);
    assert_eq!(
        thinking_of(&model),
        [Thinking::Off, Thinking::Budget(32), Thinking::Off],
        "only the second try thinks"
    );
    // The first answer's sentence ends before the second's.
    assert!(
        events.contains(&EngineEvent::TextDelta("\n".into())),
        "{events:?}"
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_claim_asked_again_that_still_calls_nothing_ends_the_turn() {
    let model = fakes::model(vec![
        says(&["Je vais regarder ça."]),
        says(&["Je vais regarder ça."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Regarde.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2, "asked again once, not more");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_report_after_a_tool_ran_is_not_asked_again() {
    let model = fakes::model(vec![
        calls(&[("files.search", r#"{"query":"cv"}"#)]),
        says(&["C'est noté, j'ai trouvé ton CV."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("cv.pdf"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Trouve mon CV.", vec![]),
    )
    .await;

    assert_eq!(
        model.requests().len(),
        2,
        "a second try could run the tool twice"
    );
    assert_eq!(used(&events), ["files.search"]);
}

#[tokio::test]
async fn an_answer_that_claims_nothing_is_not_asked_again() {
    let model = fakes::model(vec![says(&["Il est 19 h 30."])]);
    let tools = FakeTools::new(&[]);
    run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Quelle heure est-il ?", vec![]),
    )
    .await;
    assert_eq!(thinking_of(&model), [Thinking::Off]);
}

#[tokio::test]
async fn with_the_thinking_mode_on_a_claim_is_not_asked_again() {
    let model = fakes::model(vec![says(&["Je vais mettre en pause l'écoute."])]);
    let tools = FakeTools::new(&[]);
    let mut turn = context("Tais-toi.", vec![]);
    turn.thinking = true;
    run(&agent(&model, &tools, &FakeGate::allowing()), turn).await;
    assert_eq!(
        thinking_of(&model),
        [Thinking::Unlimited],
        "it already thought"
    );
}
