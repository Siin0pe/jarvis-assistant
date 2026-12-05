//! Skills (ADR-0015, ADR-0023): given in memory when a plugin is enabled,
//! listed in the system prompt by name, read with `load_skill` through the
//! gate, and a plugin refused whole when one of its skills says nothing.
//! No file is read: the application reads the `skills/` folder.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, run, says, text_of, tool_names};
use jarvis_protocol::{Engine, EngineError, PluginEngineSpec, PluginId, SkillDoc};

/// `jarvis.mail` with `skills`, as `(name, text)`.
fn mail_plugin(skills: &[(&str, &str)]) -> PluginEngineSpec {
    PluginEngineSpec {
        plugin_id: PluginId::new("jarvis.mail"),
        servers: Vec::new(),
        skills: skills
            .iter()
            .map(|(name, text)| SkillDoc {
                name: (*name).to_owned(),
                text: (*text).to_owned(),
            })
            .collect(),
        tools: Vec::new(),
    }
}

#[tokio::test]
async fn skills_given_in_memory_are_listed_and_loaded_through_the_gate() {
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
        .register(mail_plugin(&[(
            "mails",
            "# Écrire un mail\nTon poli, signature.",
        )]))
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
async fn an_empty_skill_refuses_the_plugin() {
    for empty in ["", "\n  \n", "#\n##  \n"] {
        let tools = FakeTools::new(&[]);
        let engine = agent(&fakes::model(Vec::new()), &tools, &FakeGate::allowing());

        let err = engine
            .register(mail_plugin(&[("agenda", "# Agenda"), ("mails", empty)]))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, EngineError::Skills { reason, .. } if reason.contains("mails")),
            "{empty:?}: {err}"
        );
        // Nothing of it was started.
        assert_eq!(*tools.registered.lock().unwrap(), Vec::<PluginId>::new());
    }
}
