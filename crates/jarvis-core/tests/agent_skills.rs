//! Skills (ADR-0015): listed in the system prompt by name, read with
//! `load_skill` through the gate, and a plugin refused whole when one of its
//! skills cannot be read or says nothing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, run, says, text_of, tool_names};
use jarvis_protocol::{Engine, EngineError, PluginEngineSpec, PluginId};

/// Registers `jarvis.mail` with its skills in `dir`.
async fn register(
    engine: &jarvis_core::AgentLoop,
    dir: &std::path::Path,
) -> Result<(), EngineError> {
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.mail"),
            servers: Vec::new(),
            skills_dir: Some(dir.to_string_lossy().into_owned()),
            tools: Vec::new(),
        })
        .await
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
    let load_skill = requests[0]
        .tools
        .iter()
        .find(|tool| tool.name == "load_skill")
        .expect("load_skill offered");
    // The model is told the one argument it may give.
    assert_eq!(
        load_skill.input_schema["required"],
        serde_json::json!(["name"])
    );
    assert_eq!(load_skill.input_schema["additionalProperties"], false);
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

#[tokio::test]
async fn an_unreadable_skill_refuses_the_plugin() {
    // A folder named like a skill cannot be read as a file.
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("agenda.md"), "# Agenda").unwrap();
    std::fs::create_dir(dir.path().join("mails.md")).unwrap();
    let tools = FakeTools::new(&[]);
    let engine = agent(&fakes::model(Vec::new()), &tools, &FakeGate::allowing());

    let err = register(&engine, dir.path()).await.unwrap_err();
    assert!(
        matches!(&err, EngineError::Skills { reason, .. } if reason.contains("mails")),
        "{err}"
    );
    assert!(tools.registered.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_empty_skill_refuses_the_plugin() {
    for empty in [
        "", "
  
", "#
##  
",
    ] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mails.md"), empty).unwrap();
        let tools = FakeTools::new(&[]);
        let engine = agent(&fakes::model(Vec::new()), &tools, &FakeGate::allowing());

        let err = register(&engine, dir.path()).await.unwrap_err();
        assert!(
            matches!(&err, EngineError::Skills { reason, .. } if reason.contains("mails")),
            "{empty:?}: {err}"
        );
    }
}

#[tokio::test]
async fn files_that_are_not_skills_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("mails.md"), "# Écrire un mail").unwrap();
    std::fs::write(dir.path().join("notes.txt"), "").unwrap();
    let model = fakes::model(vec![says(&["ok"])]);
    let tools = FakeTools::new(&[]);
    let engine = agent(&model, &tools, &FakeGate::allowing());
    register(&engine, dir.path()).await.unwrap();

    run(&engine, context("x", vec![])).await;
    let system = text_of(&model.requests()[0].messages[0]);
    assert!(system.contains("- mails: Écrire un mail"), "{system}");
    assert!(!system.contains("notes"), "{system}");
}
