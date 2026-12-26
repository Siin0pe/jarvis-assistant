//! A turn that repeats the same call ends with one request without tools.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{
    Answer, Behavior, FakeGate, FakeTools, MockChatModel, agent, calls, context, returns, run,
    says, status, text_of,
};
use jarvis_protocol::{EngineEvent, TurnStatus};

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

/// What the turn says when `tool`, asked `times` times through `gate`, ends it
/// on the repetition and the model then answers `answer`.
async fn said_after_repeating(
    gate: FakeGate,
    times: usize,
    (tool, arguments): (&str, &str),
    answer: &str,
) -> String {
    let mut answers: Vec<Answer> = (0..times).map(|_| calls(&[(tool, arguments)])).collect();
    answers.push(says(&[answer]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
        ("jarvis.reminders", "reminders.list", returns("- r1")),
        ("mcp:gmail", "create_draft", returns("saved")),
    ]);
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        context("Annule mon rappel.", vec![]),
    )
    .await;
    assert_eq!(model.requests().len(), times + 1);
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_step_the_user_refused_is_left_undone_after_a_repetition() {
    let gate = FakeGate {
        refuse: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    };
    let call = ("reminders.cancel", "{}");
    let said = said_after_repeating(gate, 3, call, "Le rappel est annulé.").await;
    assert_eq!(said, "D'accord, je ne le fais pas.");
}

#[tokio::test]
async fn a_success_claimed_after_a_repeated_refusal_of_a_rule_is_replaced() {
    let gate = FakeGate {
        forget: Some("reminders.cancel".to_owned()),
        ..FakeGate::default()
    };
    let call = ("reminders.cancel", "{}");
    let said = said_after_repeating(gate, 3, call, "C'est fait.").await;
    assert_eq!(said, "Je ne l'ai pas encore fait.");
}

#[tokio::test]
async fn a_success_claimed_when_no_call_ran_is_replaced_after_a_repetition() {
    let call = ("create_draft", r#"{"to":["test@example.com"]}"#);
    let said = said_after_repeating(FakeGate::default(), 3, call, "C'est fait.").await;
    assert_eq!(said, "Je ne l'ai pas encore fait.");
}

#[tokio::test]
async fn a_mail_said_sent_after_a_repetition_is_corrected() {
    let call = ("create_draft", "{}");
    let said = said_after_repeating(FakeGate::default(), 4, call, "Le mail a été envoyé.").await;
    assert!(
        said.contains("Je corrige : c'est un brouillon, il n'est pas envoyé."),
        "{said}"
    );
}

#[tokio::test]
async fn a_change_claimed_after_a_repeated_reading_is_denied() {
    let gate = FakeGate {
        reads: vec!["reminders.list".to_owned()],
        ..FakeGate::default()
    };
    let claim = "Je t'ai annulé le rappel « Pain ».";
    let said = said_after_repeating(gate, 4, ("reminders.list", "{}"), claim).await;
    assert_eq!(said, format!("{claim}\nJe ne l'ai pas encore fait."));
}
