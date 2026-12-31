//! A turn that repeats the same call ends with one request without tools.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{
    Answer, Behavior, FakeGate, FakeTools, MockChatModel, agent, calls, context, returns, run,
    says, status, text_of,
};
use jarvis_protocol::TurnStatus;

/// `times` answers asking for `tool` with `arguments`, then a last one in
/// words.
fn repeating(times: usize, tool: &str, arguments: &str) -> Arc<MockChatModel> {
    let mut answers: Vec<Answer> = (0..times).map(|_| calls(&[(tool, arguments)])).collect();
    answers.push(says(&["Je n'ai rien trouvé de plus."]));
    fakes::model(answers)
}

/// The turn ended after `steps` steps, with a request without tools that
/// speaks of the repetition.
fn ended_on_the_repetition(model: &MockChatModel, steps: usize) {
    let requests = model.requests();
    assert_eq!(requests.len(), steps + 1);
    let last = &requests[steps];
    assert_eq!(last.tools, []);
    let Some(line) = last.messages.last() else {
        panic!("an empty request");
    };
    let asked = text_of(line);
    assert!(asked.contains("same tool call"), "{asked}");
    assert!(!asked.contains("12"), "{asked}");
}

#[tokio::test]
async fn the_same_result_four_times_ends_the_turn_without_a_fifth_call() {
    let model = repeating(4, "files.search", r#"{"q":"a"}"#);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("rien"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("cherche", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called().len(), 4);
    ended_on_the_repetition(&model, 4);
}

#[tokio::test]
async fn the_same_call_failing_three_times_ends_the_turn() {
    let model = repeating(3, "files.search", "{}");
    let tools = FakeTools::new(&[(
        "jarvis.files",
        "files.search",
        Behavior::Fails("disque absent".to_owned()),
    )]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("cherche", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called().len(), 3);
    ended_on_the_repetition(&model, 3);
}

#[tokio::test]
async fn a_call_set_aside_before_the_plan_three_times_ends_the_turn() {
    // An address nobody gave: the call never reaches the gate (`given.rs`).
    let model = repeating(3, "create_draft", r#"{"to":["test@example.com"]}"#);
    let tools = FakeTools::new(&[("mcp:gmail", "create_draft", returns("saved"))]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("écris un mail de test", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
    ended_on_the_repetition(&model, 3);
}
