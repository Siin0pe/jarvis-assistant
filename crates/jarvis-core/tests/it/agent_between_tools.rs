//! What a turn that chains tools says (ADR-0228): all the model writes, before
//! and between its calls, then the answer.

use crate::support::fakes;

use fakes::{Answer, FakeGate, FakeTools, agent, context, returns, run, says, status};
use jarvis_protocol::{ChatMessage, EngineEvent, FinishReason, RequestedToolCall, TurnStatus};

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
async fn words_before_a_call_no_event_shows_end_their_line() {
    let unreadable = Answer::Events(
        fakes::text(&["Je cherche."])
            .into_iter()
            .chain([fakes::finished(
                FinishReason::ToolCalls,
                vec![RequestedToolCall {
                    id: "m0".to_owned(),
                    name: "web.search".to_owned(),
                    arguments: "{".to_owned(),
                }],
            )])
            .collect(),
    );
    let model = fakes::model(vec![unreadable, says(&["Voilà."])]);
    let tools = FakeTools::new(&[("jarvis.web", "web.search", returns("résultats"))]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("cherche le musée", vec![]),
    )
    .await;

    assert_eq!(story(&events), ["text:Je cherche.\nVoilà.", "done"]);
}

#[tokio::test]
async fn a_turn_of_three_tools_says_what_is_written_between_them() {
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
            "text:Je cherche sur le web.",
            "use",
            "result",
            "text:Rien de clair, je regarde la page.",
            "use",
            "result",
            "text:Je vérifie une autre source.",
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
