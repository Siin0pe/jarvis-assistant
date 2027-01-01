//! A quiz holds nothing back: another request in the middle of it is answered
//! (JAR-886).

use crate::support::fakes;

use fakes::{FakeGate, FakeTools, agent, context, returns, run, says, turn};
use jarvis_protocol::{
    EngineEvent, PluginId, ToolCall, ToolCallId, ToolContent, ToolOutcome, ToolResult, UserInput,
};
use serde_json::json;

const STUDY: &str = "jarvis.study";
const START: &str = "study.quiz_start";
const ANSWER: &str = "study.quiz_answer";

#[tokio::test]
async fn another_request_in_the_middle_of_a_quiz_gets_its_answer() {
    let mut asked = turn(
        "t1",
        UserInput::Text {
            text: "Interroge-moi.".to_owned(),
            attachments: None,
        },
        "En quelle année a eu lieu la prise de la Bastille ?",
    );
    asked.tool_calls.push(ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(STUDY),
        tool: START.to_owned(),
        arguments: json!({ "quizId": "histoire-1" }),
        decision: None,
        summary: None,
        label: None,
    });
    asked.tool_results.push(ToolResult {
        call_id: ToolCallId::new("c1"),
        content: vec![ToolContent::Text {
            text: r#"{"quizId":"histoire-1","total":2}"#.to_owned(),
        }],
        outcome: ToolOutcome::Done,
        undo: None,
        receipt: None,
        recorded: None,
        names: None,
    });
    let tools = FakeTools::new(&[
        (STUDY, START, returns("started")),
        (STUDY, ANSWER, returns("counted")),
    ]);
    let model = fakes::model(vec![says(&["Il est midi."])]);
    let gate = FakeGate::allowing();

    let asked_now = context("Quelle heure est-il ?", vec![asked]);
    let events = run(&agent(&model, &tools, &gate), asked_now).await;

    let said: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, "Il est midi.");
    assert_eq!(model.requests().len(), 1);
    assert!(tools.called().is_empty(), "{:?}", tools.called());
}
