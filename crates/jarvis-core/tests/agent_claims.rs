//! An answer that says it acts and calls no tool is asked again once, with a
//! short thinking: only before any tool ran, and only without the
//! user's thinking mode.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{EngineEvent, FinishReason, RequestedToolCall, Thinking, TurnStatus};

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

/// Everything the turn shows and says, in order.
fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_claimed_action_with_no_call_is_asked_again_once_with_a_short_thinking() {
    let model = fakes::model(vec![
        says(&["Je vais afficher l'historique."]),
        calls(&[("ui.show", r#"{"view":"history"}"#)]),
        says(&["Voilà."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Montre-moi l'historique.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["ui.show"]);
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
async fn an_answer_asked_again_is_said_once() {
    let answer = "Je m'arrête. Dis-moi si tu veux que je continue.";
    let model = fakes::model(vec![says(&[answer]), says(&[answer])]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Stop toi, en fait.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2);
    assert_eq!(said(&events), format!("{answer}\n"));
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn the_second_try_says_nothing_before_its_call_and_the_answer_follows() {
    let mut second = fakes::text(&["Je vais afficher l'historique. ", "Je l'affiche."]);
    second.push(fakes::finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: "ui.show".to_owned(),
            arguments: r#"{"view":"history"}"#.to_owned(),
        }],
    ));
    let model = fakes::model(vec![
        says(&["Je vais afficher l'historique."]),
        fakes::Answer::Events(second),
        says(&["Voilà."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Montre-moi l'historique.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["ui.show"]);
    assert_eq!(said(&events), "Je vais afficher l'historique.\nVoilà.");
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
async fn a_claim_that_asks_a_question_waits_for_the_reply() {
    let model = fakes::model(vec![
        says(&["Je vais te le rappeler. À quelle heure ?"]),
        calls(&[("reminders.create", "{}")]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Rappelle-moi demain d'appeler le garage.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 1, "the question is not asked again");
    assert!(used(&events).is_empty(), "{events:?}");
    assert_eq!(status(&events).0, TurnStatus::Done);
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
