//! What a turn that chains tools says (ADR-0118): no pre-tool claim before
//! the first call, nothing between two tools, then the answer.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{Answer, FakeGate, FakeTools, agent, context, returns, run, says, status};
use jarvis_protocol::{
    ChatMessage, EngineEvent, FinishReason, RequestedToolCall, ToolChoice, TurnStatus,
};

/// A gate that allows every call, `tool` giving figures that change.
fn live_gate(tool: &str) -> Arc<FakeGate> {
    Arc::new(FakeGate {
        live: vec![tool.to_owned()],
        ..FakeGate::default()
    })
}

/// The model writes `text`, then asks for one call of `tool`.
fn writes_then_calls(text: &[&str], tool: &str) -> Answer {
    let mut events = fakes::text(text);
    events.push(fakes::finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: tool.to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    Answer::Events(events)
}

/// The turn's events, text joined between the steps: `text:…`, `use`,
/// `result`, `done`.
fn story(events: &[EngineEvent]) -> Vec<String> {
    let mut story: Vec<String> = Vec::new();
    for event in events {
        match event {
            EngineEvent::TextDelta(text) => match story.last_mut() {
                Some(last) if last.starts_with("text:") => last.push_str(text),
                _ => story.push(format!("text:{text}")),
            },
            EngineEvent::ToolUse(_) => story.push("use".to_owned()),
            EngineEvent::ToolResult { .. } => story.push("result".to_owned()),
            EngineEvent::Done { .. } => story.push("done".to_owned()),
            _ => {}
        }
    }
    story
}

#[tokio::test]
async fn a_turn_of_three_tools_says_only_the_answer() {
    let model = fakes::model(vec![
        writes_then_calls(&["Je cherche", " sur le web."], "web.search"),
        writes_then_calls(&["Rien de clair, ", "je regarde la page."], "web.fetch"),
        writes_then_calls(&["Je vérifie une autre source."], "web.fetch"),
        says(&["Le musée ouvre à 9 h.", " Il ferme à 18 h."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.web", "web.search", returns("résultats")),
        ("jarvis.web", "web.fetch", returns("page")),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("à quelle heure ouvre le musée ?", vec![]),
    )
    .await;

    assert_eq!(
        story(&events),
        [
            "use",
            "result",
            "use",
            "result",
            "use",
            "result",
            "text:Le musée ouvre à 9 h. Il ferme à 18 h.",
            "done",
        ]
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
    // The model reads back everything it wrote.
    let last = &model.requests()[3];
    let written: Vec<&str> = last
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Assistant { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        written,
        [
            "Je cherche sur le web.",
            "Rien de clair, je regarde la page.",
            "Je vérifie une autre source.",
        ]
    );
}

#[tokio::test]
async fn a_cut_step_after_a_tool_keeps_the_text_it_wrote() {
    let mut cut = fakes::text(&["La réponse est"]);
    cut.push(fakes::finished(
        FinishReason::Length,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: "web.search".to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    let model = fakes::model(vec![
        writes_then_calls(&[], "web.search"),
        Answer::Events(cut),
    ]);
    let tools = FakeTools::new(&[("jarvis.web", "web.search", returns("résultats"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("cherche", vec![]),
    )
    .await;

    let said: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(said.starts_with("La réponse est\n"), "{said}");
    // Only the first step's call ran: the cut one did not.
    assert_eq!(tools.called(), ["web.search"]);
}

#[tokio::test]
async fn a_figure_written_before_a_required_call_is_dropped_everywhere() {
    let model = fakes::model(vec![
        writes_then_calls(&["Le bitcoin est à 101 950 dollars.", "\n"], "web.api"),
        says(&["Le bitcoin est à 47 558 dollars."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.web", "web.api", returns("47558"))]);
    let gate = live_gate("web.api");
    let events = run(
        &agent(&model, &tools, &gate),
        context("le bitcoin est à combien ?", vec![]),
    )
    .await;

    assert_eq!(
        story(&events),
        [
            "use",
            "result",
            "text:Le bitcoin est à 47 558 dollars.",
            "done"
        ]
    );
    let read_back = format!("{:?}", model.requests()[1].messages);
    assert!(!read_back.contains("101 950"));
}

#[tokio::test]
async fn a_live_figure_requires_a_call_at_the_first_step_only() {
    let asked = |request: &'static str, live: &'static str| async move {
        let model = fakes::model(vec![
            writes_then_calls(&[], "web.search"),
            says(&["Il fait 7 °C."]),
        ]);
        let tools = FakeTools::new(&[("jarvis.web", "web.search", returns("7 °C"))]);
        let gate = live_gate(live);
        run(&agent(&model, &tools, &gate), context(request, vec![])).await;
        let choices: Vec<ToolChoice> = model.requests().iter().map(|r| r.tool_choice).collect();
        choices
    };
    assert_eq!(
        asked("quel temps fait-il à Lyon ?", "web.search").await,
        [ToolChoice::Required, ToolChoice::Free]
    );
    assert_eq!(
        asked("qui a peint la Joconde ?", "web.search").await,
        [ToolChoice::Free, ToolChoice::Free]
    );
    // No tool offered knows it: a required call could only be useless.
    assert_eq!(
        asked("quel temps fait-il à Lyon ?", "other.tool").await,
        [ToolChoice::Free, ToolChoice::Free]
    );
}
