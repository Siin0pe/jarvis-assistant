//! The user's words go only to a tool whose manifest declares `hearsRequest`
//! (ADR-0182, ADR-0191), and only such a tool may mark a refused call unrun.

use crate::support::fakes;
use crate::support::permissions::{DATA, INSTALLATION, MODELS, Paths, Saved, settings};

use std::sync::Arc;

use fakes::{
    Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says, status, turn,
};
use jarvis_core::{AgentLoop, EventBus, OwnFolders, PermissionGate};
use jarvis_protocol::{
    Engine, EngineEvent, PluginEngineSpec, PluginId, ToolCall, ToolCallId, ToolContent, ToolEffect,
    ToolOutcome, ToolPolicy, ToolResult, Turn, TurnStatus, UserInput,
};
use serde_json::json;

fn policy(name: &str, effect: ToolEffect, hears_request: bool) -> ToolPolicy {
    ToolPolicy {
        name: name.to_owned(),
        effect,
        confirm_when: None,
        shallow: false,
        summary: None,
        receipt: None,
        label: None,
        paths: Vec::new(),
        path_lookup: None,
        ids: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request,
        mail: None,
        opens: Vec::new(),
        slow: None,
        suggestion: None,
        card: Vec::new(),
    }
}

fn past_turn(id: &str, request: &str, plugin: &str, tool: &str) -> Turn {
    let call_id = ToolCallId::new(format!("{id}.1"));
    let mut past = turn(
        id,
        UserInput::Text {
            text: request.to_owned(),
            attachments: None,
        },
        "OK.",
    );
    past.tool_calls.push(ToolCall {
        id: call_id.clone(),
        plugin_id: PluginId::new(plugin),
        tool: tool.to_owned(),
        arguments: json!({}),
        decision: None,
        summary: None,
        label: None,
    });
    past.tool_results.push(ToolResult {
        call_id,
        content: vec![ToolContent::Text {
            text: "ok".to_owned(),
        }],
        outcome: ToolOutcome::Done,
        undo: None,
        receipt: None,
        awaits: None,
        answer: None,
        names: None,
    });
    past
}

#[tokio::test]
async fn only_a_tool_declaring_hears_request_receives_what_the_user_said() {
    let model = fakes::model(vec![
        calls(&[
            ("custom.create", r#"{"text":"le chien"}"#),
            ("reminders.create", r#"{"text":"le chien"}"#),
        ]),
        says(&["C'est noté."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.custom", "custom.create", returns("created")),
        ("jarvis.reminders", "reminders.create", returns("created")),
    ]);
    let gate = FakeGate {
        hears: vec!["custom.create".to_owned()],
        ..FakeGate::default()
    };
    let request = "rappelle-moi à quinze heures de sortir le chien";
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        context(request, vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called().len(), 2);
    let heard = tools.heard.lock();
    let [(tool, said)] = heard.as_slice() else {
        unreachable!("one call heard the user: {heard:?}");
    };
    assert_eq!(tool, "custom.create");
    assert_eq!(said[0].said, request);
}

#[tokio::test]
async fn a_call_a_hearing_tool_ran_nothing_of_backs_no_claim() {
    let claim = "C'est noté, j'ai ajouté cinq minutes.";
    let model = fakes::model(vec![
        calls(&[("reminders.update", r#"{"id":"r1"}"#)]),
        says(&[claim]),
        says(&[claim]),
    ]);
    let tools = FakeTools::new(&[(
        "jarvis.reminders",
        "reminders.update",
        Behavior::Unrun("Not run.".to_owned()),
    )]);
    let gate = FakeGate {
        hears: vec!["reminders.update".to_owned()],
        ..FakeGate::default()
    };
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        context("Prolonge le minuteur.", vec![]),
    )
    .await;

    let shown: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!shown.contains(claim), "{shown}");
    assert_eq!(model.requests().len(), 3, "the claim is asked again");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn after_a_read_a_change_a_hearing_tool_ran_nothing_of_backs_no_claim() {
    let claim = "C'est noté, j'ai ajouté cinq minutes.";
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.update", r#"{"id":"r1"}"#)]),
        says(&[claim]),
        says(&[claim]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("r1")),
        (
            "jarvis.reminders",
            "reminders.update",
            Behavior::Unrun("Not run.".to_owned()),
        ),
    ]);
    let gate = FakeGate {
        reads: vec!["reminders.list".to_owned()],
        hears: vec!["reminders.list".to_owned(), "reminders.update".to_owned()],
        ..FakeGate::default()
    };
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        context("Prolonge le minuteur.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 4, "the claim is asked again");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_tool_without_hears_request_gets_no_words_and_its_unrun_is_ignored() {
    let claim = "C'est noté, j'ai ajouté cinq minutes.";
    let model = fakes::model(vec![
        calls(&[("reminders.update", r#"{"id":"r1"}"#)]),
        says(&[claim]),
    ]);
    // Even under `jarvis.reminders`, no `hearsRequest` in the gate means no
    // words and no trusted `unrun`.
    let tools = FakeTools::new(&[(
        "jarvis.reminders",
        "reminders.update",
        Behavior::Unrun("Not run.".to_owned()),
    )]);
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context("Prolonge le minuteur.", vec![]),
    )
    .await;

    assert_eq!(*tools.heard.lock(), Vec::new());
    assert_eq!(model.requests().len(), 2, "the claim is not asked again");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn the_real_gate_grants_words_and_done_from_the_manifest_alone() {
    let bus = EventBus::new();
    let gate = PermissionGate::new(
        bus,
        Arc::new(Paths),
        Arc::new(Saved::default()),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[INSTALLATION],
        },
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let model = fakes::model(vec![
        calls(&[
            ("reminders.create", r#"{"text":"le chien"}"#),
            ("notes.add", r#"{"text":"le chien"}"#),
        ]),
        says(&["C'est noté."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.create", returns("created")),
        ("jarvis.notes", "notes.add", returns("added")),
    ]);
    let engine = AgentLoop::new(model, tools.clone(), Arc::new(gate));
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.reminders"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: vec![
                policy(
                    "reminders.create",
                    crate::support::permissions::CHANGE_EFFECT,
                    true,
                ),
                policy(
                    "reminders.list",
                    crate::support::permissions::READ_EFFECT,
                    true,
                ),
            ],
        })
        .await
        .unwrap();
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.notes"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: vec![policy(
                "notes.add",
                crate::support::permissions::CHANGE_EFFECT,
                false,
            )],
        })
        .await
        .unwrap();

    let history = vec![
        past_turn(
            "t1",
            "Mets un rappel",
            "jarvis.reminders",
            "reminders.create",
        ),
        past_turn("t2", "Mes rappels", "jarvis.reminders", "reminders.list"),
    ];
    let events = run(&engine, context("Mets un minuteur", history)).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.create", "notes.add"]);
    let heard = tools.heard.lock();
    let [(tool, said)] = heard.as_slice() else {
        unreachable!("one call heard the user: {heard:?}");
    };
    assert_eq!(tool, "reminders.create");
    let summary: Vec<(&str, bool)> = said.iter().map(|t| (t.said.as_str(), t.done)).collect();
    assert_eq!(
        summary,
        [
            ("Mets un minuteur", false),
            ("Mes rappels", false),
            ("Mets un rappel", true),
        ]
    );
}
