//! The agent loop's turns, plans and guards, with doubles of the model, the
//! tools and the gate.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{
    Answer, Behavior, FakeGate, FakeTools, MockChatModel, calls, context, returns, run, says,
    status, turn,
};
use jarvis_core::AgentLoop;
use jarvis_protocol::{ChatError, ChatMessage};
use jarvis_protocol::{
    Engine, EngineEvent, PluginEngineSpec, PluginId, ToolContent, TurnStatus, UserInput,
};

fn agent(model: &Arc<MockChatModel>, tools: &Arc<FakeTools>, gate: &Arc<FakeGate>) -> AgentLoop {
    AgentLoop::new(model.clone(), tools.clone(), gate.clone())
}

/// The names of the tools offered in a request.
fn tool_names(request: &jarvis_protocol::ChatRequest) -> Vec<&str> {
    request
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect()
}

fn text_of(message: &ChatMessage) -> String {
    match message {
        ChatMessage::System(text)
        | ChatMessage::Assistant { text, .. }
        | ChatMessage::Tool { text, .. } => text.clone(),
        ChatMessage::User(parts) => parts
            .iter()
            .filter_map(|part| match part {
                ToolContent::Text { text } => Some(text.clone()),
                ToolContent::Image { .. } => None,
            })
            .collect(),
    }
}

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
    assert!(!request.thinking);
    // Only the core tool `ui.show` without plugins or skills.
    assert_eq!(tool_names(request), ["ui.show"]);
    let system = text_of(&request.messages[0]);
    assert!(system.contains("Answer in French"), "{system}");
    assert!(system.contains("No Markdown"), "{system}");
    // 08:30 UTC is given as Paris time: the model does no conversion.
    assert!(
        system.contains("2026-12-04 09:30 (UTC+01:00) in the user's time zone, Europe/Paris"),
        "{system}"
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
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| match event {
            EngineEvent::ToolUse(_) => "use",
            EngineEvent::ToolResult(_) => "result",
            EngineEvent::TextDelta(_) => "text",
            EngineEvent::Done { .. } => "done",
            EngineEvent::ToolProgress { .. } => "progress",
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
        ["files.search", "files.delete", "ui.show"]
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
    let refused = events
        .iter()
        .find_map(|event| match event {
            EngineEvent::ToolResult(result) if result.is_error => Some(result.clone()),
            _ => None,
        })
        .unwrap();
    assert!(matches!(&refused.content[0], ToolContent::Text { text } if text.contains("refused")));
    let told = text_of(model.requests()[1].messages.last().unwrap());
    assert!(
        told.starts_with("Error: refused: the user said no"),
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
    run(&agent(&model, &tools, &gate), context("x", vec![])).await;
    assert_eq!(tools.called(), ["files.search"]);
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

#[tokio::test]
async fn after_12_steps_the_model_wraps_up_without_tools() {
    let mut answers: Vec<Answer> = (0..12).map(|_| calls(&[("files.search", "{}")])).collect();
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
async fn skills_are_listed_and_loaded_through_the_gate() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("mails.md"),
        "# Écrire un mail\nTon poli, signature.",
    )
    .unwrap();
    let model = fakes::model(vec![
        calls(&[("load_skill", r#"{"name":"mails"}"#)]),
        calls(&[("load_skill", r#"{"name":"absent"}"#)]),
        says(&["ok"]),
        says(&["ok"]),
    ]);
    let tools = FakeTools::new(&[]);
    let gate = FakeGate::allowing();
    let engine = agent(&model, &tools, &gate);
    let plugin = PluginId::new("jarvis.mail");
    engine
        .register(PluginEngineSpec {
            plugin_id: plugin.clone(),
            servers: Vec::new(),
            skills_dir: Some(dir.path().to_string_lossy().into_owned()),
            tools: Vec::new(),
        })
        .await
        .unwrap();
    assert_eq!(
        *tools.registered.lock().unwrap(),
        std::slice::from_ref(&plugin)
    );

    run(&engine, context("écris à Paul", vec![])).await;
    let requests = model.requests();
    let system = text_of(&requests[0].messages[0]);
    assert!(system.contains("- mails: Écrire un mail"), "{system}");
    assert!(
        requests[0]
            .tools
            .iter()
            .any(|tool| tool.name == "load_skill")
    );
    assert_eq!(gate.plans(), [vec!["load_skill"], vec!["load_skill"]]);
    let loaded = text_of(&requests[1].messages[requests[1].messages.len() - 1]);
    assert!(loaded.contains("Ton poli, signature."), "{loaded}");
    let missing = text_of(&requests[2].messages[requests[2].messages.len() - 1]);
    assert!(missing.starts_with("Error: no skill called"), "{missing}");

    engine.unregister(&plugin).await;
    run(&engine, context("et maintenant", vec![])).await;
    let after = &model.requests()[3];
    assert!(!text_of(&after.messages[0]).contains("mails"));
    assert_eq!(tool_names(after), ["ui.show"]);
    assert!(tools.registered.lock().unwrap().is_empty());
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
    assert_eq!(tool_names(&model.requests()[0]), ["ui.show"]);
}

#[tokio::test]
async fn unreadable_skills_refuse_the_plugin() {
    let tools = FakeTools::new(&[]);
    let engine = agent(&fakes::model(Vec::new()), &tools, &FakeGate::allowing());
    let missing = tempfile::tempdir().unwrap().path().join("no-such-folder");
    let result = engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.mail"),
            servers: Vec::new(),
            skills_dir: Some(missing.to_string_lossy().into_owned()),
            tools: Vec::new(),
        })
        .await;
    assert!(
        result.is_err(),
        "a plugin with unreadable skills was enabled"
    );
    // Nothing of it was started.
    assert_eq!(*tools.registered.lock().unwrap(), Vec::<PluginId>::new());
}
