//! A request in two steps, « ouvre les paramètres de la voix et dis-moi ce
//! que je peux y changer »: the model opens the page, reads in the result
//! what the page holds, and answers with it.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, run, says, status};
use jarvis_protocol::{ChatMessage, EngineEvent, ToolContent, ToolOutcome, TurnStatus};

#[tokio::test]
async fn the_model_opens_the_voice_settings_then_answers_with_what_they_hold() {
    let model = fakes::model(vec![
        calls(&[("ui.show", r#"{"view":"settings","page":"model"}"#)]),
        says(&["Tu peux changer ma voix, le micro et le réveil par mon nom."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context(
            "ouvre les paramètres de la voix et dis-moi ce que je peux y changer",
            vec![],
        ),
    )
    .await;

    // The page opens, then the turn ends on the answer.
    let result = events
        .iter()
        .find_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some(result),
            _ => None,
        })
        .expect("the call has a result");
    assert_eq!(result.outcome, ToolOutcome::Done);
    assert_eq!(status(&events).0, TurnStatus::Done);
    let said: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        "Tu peux changer ma voix, le micro et le réveil par mon nom."
    );

    // The second step reads what the opened page holds.
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let read: Vec<&str> = requests[1]
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let [read] = read.as_slice() else {
        panic!("one tool result: {read:?}");
    };
    for holds in [
        "settings page model",
        "Jarvis's voice",
        "microphone",
        "saying its name",
    ] {
        assert!(read.contains(holds), "{read}");
    }
    assert!(
        result.content.contains(&ToolContent::Text {
            text: (*read).to_owned()
        }),
        "the HUD shows the result the model read"
    );
}
