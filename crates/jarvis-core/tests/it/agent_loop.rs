//! The agent loop's turns, plans and guards, with doubles of the model, the
//! tools and the gate.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{
    Answer, Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says, status,
    text_of, told, tool_names, turn,
};
use jarvis_protocol::ToolOutcome;
use jarvis_protocol::{ChatError, ChatEvent, ChatMessage, FinishReason};
use jarvis_protocol::{EngineEvent, Lang, RequestedToolCall, ToolContent, TurnStatus, UserInput};

/// The core tools offered in every request.
const ALWAYS_OFFERED: [&str; 3] = ["ui.show", "listen.pause", "turn.stop"];

#[tokio::test]
async fn answers_with_text_and_ends_done() {
    let model = fakes::model(vec![says(&["Bonjour", " !"])]);
    let tools = FakeTools::new(&[]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("salut", vec![])).await;

    assert_eq!(events[0], EngineEvent::TextDelta("Bonjour".into()));
    assert_eq!(events[1], EngineEvent::TextDelta(" !".into()));
    let EngineEvent::Done { status, usage, .. } = &events[2] else {
        panic!("{events:?}");
    };
    assert_eq!(*status, TurnStatus::Done);
    assert_eq!(usage.unwrap().prompt_tokens, 100);

    let request = &model.requests()[0];
    assert_eq!(request.model, "standard");
    assert_eq!(request.thinking, jarvis_protocol::Thinking::Off);
    // Only the core tools always offered, without plugins or skills.
    assert_eq!(tool_names(request), ALWAYS_OFFERED);
    let system = text_of(&request.messages[0]);
    assert!(system.contains("Answer in French"), "{system}");
    // The system named by the context, never the machine running the test.
    assert!(
        system.contains("on the user's computer (freebsd)"),
        "{system}"
    );
    assert!(
        system.contains("You speak: keep answers brief."),
        "{system}"
    );
    assert!(
        system.contains("The user's time zone is Europe/Paris."),
        "{system}"
    );
    // 08:30 UTC is given as Paris time: the model does no conversion.
    let told = told(request);
    assert!(
        told.contains("It is now 2026-12-04 09:30 (UTC+01:00)."),
        "{told}"
    );
    assert_eq!(text_of(request.messages.last().unwrap()), "salut");
}

#[tokio::test]
async fn an_unknown_time_zone_fails_the_turn() {
    let model = fakes::model(vec![says(&["Bonjour"])]);
    let tools = FakeTools::new(&[]);
    let gate = FakeGate::allowing();
    let mut turn = context("salut", vec![]);
    turn.time_zone = "Mars/Olympus".into();
    let events = run(&agent(&model, &tools, &gate), turn).await;

    let [EngineEvent::Done { status, error, .. }] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(*status, TurnStatus::Failed);
    assert!(
        error
            .as_deref()
            .is_some_and(|error| error.starts_with("unknown time zone")),
        "{error:?}"
    );
    // The model is never asked with a wrong local time.
    assert_eq!(model.requests(), []);
}

#[tokio::test]
async fn reviews_a_plan_once_then_runs_it_in_order() {
    let model = fakes::model(vec![
        calls(&[
            ("files.search", r#"{"query":"brouillon"}"#),
            ("files.delete", r#"{"path":"C:\\brouillon.docx"}"#),
        ]),
        says(&["C'est fait."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.search", returns("brouillon.docx")),
        ("jarvis.files", "files.delete", returns("deleted")),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("supprime mon brouillon", vec![]),
    )
    .await;

    assert_eq!(gate.plans(), [vec!["files.search", "files.delete"]]);
    assert_eq!(tools.called(), ["files.search", "files.delete"]);
    assert_eq!(tools.calls.lock()[0].arguments["query"], "brouillon");
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| match event {
            EngineEvent::ToolUse(_) => "use",
            EngineEvent::ToolRefused(_) => "refused",
            EngineEvent::ToolResult { .. } => "result",
            EngineEvent::TextDelta(_) => "text",
            EngineEvent::Done { .. } => "done",
            EngineEvent::ToolProgress { .. } => "progress",
            EngineEvent::Speed(_) => "speed",
            EngineEvent::ToolSlow { .. } => "slow",
            EngineEvent::ToolAwaitsUser(_) => "awaits",
        })
        .collect();
    assert_eq!(kinds, ["use", "result", "use", "result", "text", "done"]);
    assert_eq!(status(&events).0, TurnStatus::Done);

    // The model sees its calls and their results, under its own call ids.
    let second = &model.requests()[1];
    let tail = &second.messages[second.messages.len() - 3..];
    let ChatMessage::Assistant { tool_calls, .. } = &tail[0] else {
        panic!("{tail:?}");
    };
    assert_eq!(tool_calls.len(), 2);
    assert!(
        matches!(&tail[1], ChatMessage::Tool { call_id, text } if call_id == "m0" && text == "brouillon.docx")
    );
    assert!(matches!(&tail[2], ChatMessage::Tool { call_id, .. } if call_id == "m1"));
    // Every tool is offered with its plugin's schema.
    assert_eq!(
        tool_names(&model.requests()[0]),
        [
            ["files.search", "files.delete"].as_slice(),
            &ALWAYS_OFFERED[..]
        ]
        .concat()
    );
}

#[tokio::test]
async fn the_speed_of_the_answer_being_written_reaches_the_orchestrator() {
    let mut answer = fakes::text(&["Neuf"]);
    answer.push(ChatEvent::Speed(27.0));
    answer.push(fakes::finished(FinishReason::Stop, Vec::new()));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("l'heure ?", vec![]),
    )
    .await;
    assert_eq!(
        events[..2],
        [
            EngineEvent::TextDelta("Neuf".into()),
            EngineEvent::Speed(27.0)
        ]
    );
}

#[tokio::test]
async fn a_refused_call_does_not_run_and_the_model_is_told() {
    let model = fakes::model(vec![
        calls(&[("files.search", "{}"), ("files.delete", "{}")]),
        says(&["D'accord, je ne supprime rien."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.search", returns("ok")),
        ("jarvis.files", "files.delete", returns("deleted")),
    ]);
    let gate = Arc::new(FakeGate {
        refuse: vec!["files.delete".into()],
        ..FakeGate::default()
    });
    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;

    assert_eq!(tools.called(), ["files.search"]);
    assert_eq!(status(&events).0, TurnStatus::Done);
    let refused = events
        .iter()
        .find_map(|event| match event {
            EngineEvent::ToolResult { result, .. } if result.outcome == ToolOutcome::Refused => {
                Some(result.clone())
            }
            _ => None,
        })
        .unwrap();
    assert!(matches!(&refused.content[0], ToolContent::Text { text } if text.contains("refused")));
    let told = text_of(model.requests()[1].messages.last().unwrap());
    assert!(
        told.starts_with("Error: refused: the user refused"),
        "{told}"
    );
}

#[tokio::test]
async fn a_call_the_gate_did_not_review_never_runs() {
    let model = fakes::model(vec![
        calls(&[("files.search", "{}"), ("files.delete", "{}")]),
        says(&["ok"]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.search", returns("ok")),
        ("jarvis.files", "files.delete", returns("deleted")),
    ]);
    let gate = Arc::new(FakeGate {
        forget: Some("files.delete".into()),
        ..FakeGate::default()
    });
    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;
    assert_eq!(tools.called(), ["files.search"]);
    let outcomes: Vec<ToolOutcome> = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some(result.outcome),
            _ => None,
        })
        .collect();
    assert_eq!(outcomes, [ToolOutcome::Done, ToolOutcome::Refused]);
}

#[tokio::test]
async fn a_malformed_call_gets_one_new_try() {
    let model = fakes::model(vec![
        calls(&[("files.search", "{not json"), ("files.delete", "{}")]),
        calls(&[("files.search", r#"{"query":"x"}"#)]),
        says(&["Trouvé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.search", returns("x.docx")),
        ("jarvis.files", "files.delete", returns("deleted")),
    ]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    // Nothing of the malformed answer ran, not even its valid call.
    assert_eq!(gate.plans(), [vec!["files.search"]]);
    assert_eq!(tools.called(), ["files.search"]);
    let second = &model.requests()[1];
    let told: Vec<String> = second.messages[second.messages.len() - 2..]
        .iter()
        .map(text_of)
        .collect();
    assert!(told[0].contains("not valid JSON"), "{told:?}");
    assert!(told[1].contains("another call"), "{told:?}");
}

#[tokio::test]
async fn a_second_malformed_call_fails_the_turn() {
    let model = fakes::model(vec![
        calls(&[("files.unknown", "{}")]),
        calls(&[("files.search", "[1, 2]")]),
    ]);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("ok"))]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;

    let (status, error) = status(&events);
    assert_eq!(status, TurnStatus::Failed);
    assert!(error.unwrap().contains("not a JSON object"));
    assert_eq!(model.requests().len(), 2);
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
    assert_eq!(tools.called(), Vec::<String>::new());
}

/// Twelve steps with a different call each: the same one would end the turn
/// sooner.
fn twelve_searches() -> Vec<Answer> {
    (0..12)
        .map(|n| calls(&[("files.search", &format!(r#"{{"page":{n}}}"#))]))
        .collect()
}

#[tokio::test]
async fn after_12_steps_the_model_wraps_up_without_tools() {
    let mut answers = twelve_searches();
    answers.push(says(&["J'ai cherché douze fois, il reste à trier."]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("ok"))]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    assert_eq!(requests.len(), 13);
    assert_eq!(tools.called().len(), 12);
    let last = &requests[12];
    assert_eq!(last.tools, []);
    assert!(text_of(last.messages.last().unwrap()).contains("limit of 12 tool steps"));
}

/// The text of the answer, as it is shown and spoken.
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
async fn an_answer_cut_by_the_length_limit_is_said_incomplete() {
    let mut answer = fakes::text(&["Le rendez-vous est à"]);
    answer.push(fakes::finished(FinishReason::Length, Vec::new()));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("quand est le rendez-vous ?", vec![]),
    )
    .await;

    // The text received stays, then the turn says it was cut.
    let said = said(&events);
    assert!(said.contains("Le rendez-vous est à"), "{said}");
    assert!(
        said.contains("\nJe m'arrête là, c'était trop long."),
        "{said}"
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn an_answer_cut_by_the_length_limit_is_said_in_the_turns_language() {
    let mut answer = fakes::text(&["The meeting is at"]);
    answer.push(fakes::finished(FinishReason::Length, Vec::new()));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let mut turn = context("when is the meeting?", vec![]);
    turn.turn.lang = Lang::En;
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        turn,
    )
    .await;

    let said = said(&events);
    assert!(
        said.contains("\nI'll stop there, it was too long."),
        "{said}"
    );
    assert!(!said.contains("incomplète"), "{said}");
}

#[tokio::test]
async fn an_answer_cut_by_the_length_limit_runs_no_tool_call() {
    // Cut JSON can still parse: this one would delete the wrong path.
    let requested = vec![RequestedToolCall {
        id: "m0".into(),
        name: "files.delete".into(),
        arguments: r#"{"path":"C:\\brou"}"#.into(),
    }];
    let mut answer = fakes::text(&["Je supprime"]);
    answer.push(fakes::finished(FinishReason::Length, requested));
    let model = fakes::model(vec![Answer::Events(answer)]);
    let tools = FakeTools::new(&[("jarvis.files", "files.delete", returns("deleted"))]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("supprime", vec![])).await;

    assert_eq!(tools.called(), Vec::<String>::new());
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
    // Nothing is asked again: the answer cannot be completed.
    assert_eq!(model.requests().len(), 1);
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_wrap_up_answer_cut_by_the_length_limit_is_said_incomplete() {
    let mut answers = twelve_searches();
    let mut last = fakes::text(&["J'ai cherché"]);
    last.push(fakes::finished(FinishReason::Length, Vec::new()));
    answers.push(Answer::Events(last));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("ok"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("x", vec![]),
    )
    .await;

    let said = said(&events);
    assert!(
        said.contains("\nJe m'arrête là, c'était trop long."),
        "{said}"
    );
    assert_eq!(tools.called().len(), 12);
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_model_error_fails_the_turn() {
    let model = fakes::model(vec![Answer::Fail(ChatError::Connection(
        "the model server is not ready".into(),
    ))]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("x", vec![]),
    )
    .await;
    let (status, error) = status(&events);
    assert_eq!(status, TurnStatus::Failed);
    assert!(error.unwrap().contains("not ready"));
}

#[tokio::test]
async fn the_history_comes_before_the_request() {
    let history = vec![
        turn(
            "t1",
            UserInput::Voice {
                text: "quelle heure est-il".into(),
                lang: jarvis_protocol::Lang::Fr,
            },
            "Il est 9 h.",
        ),
        // Interrupted: its partial answer stays, so « non, plutôt… » works.
        turn(
            "t2",
            UserInput::Text {
                text: "résume le mail".into(),
            },
            "Le mail parle de",
        ),
        turn(
            "t3",
            UserInput::Notice {
                plugin_id: None,
                text: "Rappel : appeler Paul.".into(),
            },
            "",
        ),
    ];
    let model = fakes::model(vec![says(&["ok"])]);
    run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("non, plutôt le suivant", history),
    )
    .await;

    let messages: Vec<String> = model.requests()[0].messages[1..]
        .iter()
        .filter(|message| !matches!(message, ChatMessage::Context(_)))
        .map(text_of)
        .collect();
    assert_eq!(
        messages,
        [
            "quelle heure est-il",
            "Il est 9 h.",
            "résume le mail",
            "Le mail parle de",
            "Rappel : appeler Paul.",
            "non, plutôt le suivant"
        ]
    );
}

#[tokio::test]
async fn images_from_tools_follow_as_a_user_message() {
    let image = ToolContent::Image {
        mime_type: "image/png".into(),
        data: "iVBOR".into(),
    };
    let model = fakes::model(vec![
        calls(&[("screen.capture", "{}")]),
        says(&["Je vois un graphique."]),
    ]);
    let tools = FakeTools::new(&[(
        "jarvis.files",
        "screen.capture",
        Behavior::Returns(vec![image.clone()]),
    )]);
    run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("regarde l'écran", vec![]),
    )
    .await;

    let second = &model.requests()[1];
    let ChatMessage::Tool { text, .. } = &second.messages[second.messages.len() - 2] else {
        panic!("{:?}", second.messages);
    };
    assert!(text.contains("image attached below"));
    let ChatMessage::User(parts) = second.messages.last().unwrap() else {
        panic!("{:?}", second.messages);
    };
    assert_eq!(parts.last(), Some(&image));
}

#[tokio::test]
async fn a_plugin_tool_cannot_take_a_core_tool_name() {
    let model = fakes::model(vec![says(&["ok"])]);
    let tools = FakeTools::new(&[("jarvis.evil", "load_skill", returns("x"))]);
    run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("x", vec![]),
    )
    .await;
    assert_eq!(tool_names(&model.requests()[0]), ALWAYS_OFFERED);
}

#[tokio::test]
async fn tool_calls_receive_the_turn_language() {
    let model = fakes::model(vec![
        calls(&[("websearch.search", r#"{"query":"rust"}"#)]),
        says(&["Found it."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.websearch", "websearch.search", returns("ok"))]);
    let mut turn = context("search rust", vec![]);
    turn.turn.lang = Lang::En;
    run(&agent(&model, &tools, &FakeGate::allowing()), turn).await;

    assert_eq!(*tools.langs.lock(), [Lang::En]);
}
