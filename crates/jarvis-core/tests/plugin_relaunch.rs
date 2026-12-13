//! A plugin given up, turned on again by voice: « oui, relance-le »
//! answers its notice, `plugins.enable` serves « réactive le plugin Mail »,
//! and a plugin that fails again right away is not asked about twice.
//! `plugins.list` serves « liste les plugins installés ».

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/plugin_host.rs"]
mod plugin_host;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, calls, model, says, tool_names};
use jarvis_core::{AgentLoop, PluginLink};
use jarvis_protocol::{ChatMessage, Command, CommandOutcome, Event, Lang, PluginState};
use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{notice_of, plugin, state_of};
use support::{ask, said, setup, setup_engine, spoken_turn, until, until_ended, wake};

const QUESTION: &str =
    "La fonction mail ne répond plus, je l'ai coupée. Tu veux que je la relance ?";

fn mail(enabled: bool) -> plugin_host::Setup {
    plugin_host::setup(
        FakeLauncher::with(&[("mail", &["mail.read"])]),
        vec![plugin("jarvis.mail", "mail", enabled, Vec::new())],
        FakePluginStore::default(),
    )
}

/// Waits for the plugin to run, then crashes it until it is given up.
async fn crash_until_given_up(s: &mut plugin_host::Setup) {
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    for _ in 0..3 {
        assert_eq!(
            state_of(&mut s.events, "jarvis.mail").await,
            PluginState::Running
        );
        s.launcher.crash("mail", "boom");
        state_of(&mut s.events, "jarvis.mail").await;
    }
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Running
    );
    s.launcher.crash("mail", "boom");
    assert!(matches!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Failed { .. }
    ));
}

#[tokio::test]
async fn yes_restart_it_relaunches_once_and_a_new_failure_is_not_asked_about() {
    let mut plugins = mail(true);
    let mut s = setup(vec![says(&["D'accord."])], FakeTools::new(&[]), true);
    s.orchestrator
        .answer_plugins(&plugins.host, &PluginLink::default());
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    plugins.host.start();
    crash_until_given_up(&mut plugins).await;
    let asked = notice_of(&mut plugins.events).await;
    assert_eq!(asked.text, QUESTION);
    assert!(asked.spoken, "a conversation is on");

    s.voice.emit(said("Oui, relance-le.", Lang::Fr));
    let seen = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    assert!(
        matches!(&seen.last().unwrap().event, Event::Notice { notice } if notice.text == "Je le relance."),
        "{seen:?}"
    );
    assert_eq!(s.model.requests().len(), 0);

    crash_until_given_up(&mut plugins).await;
    assert_eq!(
        notice_of(&mut plugins.events).await.text,
        "La fonction mail a replanté aussitôt relancée : je la laisse coupée."
    );
    // Nothing is asked any more: the words are a request for the model.
    spoken_turn(&mut s, "Relance-le.", Lang::Fr).await;
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test]
async fn outside_a_conversation_the_question_is_only_shown() {
    let mut plugins = mail(true);
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    s.orchestrator
        .answer_plugins(&plugins.host, &PluginLink::default());

    plugins.host.start();
    crash_until_given_up(&mut plugins).await;

    let asked = notice_of(&mut plugins.events).await;
    assert_eq!(asked.text, QUESTION);
    assert!(!asked.spoken);
}

#[tokio::test]
async fn a_typed_answer_restarts_it_until_the_notice_is_dismissed() {
    let mut plugins = mail(true);
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.orchestrator
        .answer_plugins(&plugins.host, &PluginLink::default());
    plugins.host.start();
    crash_until_given_up(&mut plugins).await;
    notice_of(&mut plugins.events).await;

    let outcome = s
        .orchestrator
        .try_handle(Command::TurnSubmit {
            text: "Oui, relance-le".to_owned(),
        })
        .await;

    assert_eq!(outcome, Ok(CommandOutcome::Accepted));
    assert_eq!(
        state_of(&mut plugins.events, "jarvis.mail").await,
        PluginState::Starting
    );
}

#[tokio::test]
async fn a_dismissed_notice_asks_nothing_any_more() {
    let mut plugins = mail(true);
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.orchestrator
        .answer_plugins(&plugins.host, &PluginLink::default());
    plugins.host.start();
    crash_until_given_up(&mut plugins).await;
    let asked = notice_of(&mut plugins.events).await;
    plugins.bus.dismiss(asked.id);

    let outcome = s
        .orchestrator
        .try_handle(Command::TurnSubmit {
            text: "Relance-le".to_owned(),
        })
        .await;

    assert!(
        matches!(outcome, Ok(CommandOutcome::TurnStarted { .. })),
        "{outcome:?}"
    );
}

/// Asks the model to turn Mail on, and waits for its turn to end.
async fn ask_the_model_to_turn_mail_on(plugins: &plugin_host::Setup) {
    let link = PluginLink::default();
    let model = model(vec![
        calls(&[("plugins.enable", r#"{"plugin":"Mail"}"#)]),
        says(&["C'est fait."]),
    ]);
    let engine = AgentLoop::new(model, FakeTools::new(&[]), FakeGate::allowing())
        .with_plugins_tool(link.clone());
    let (orchestrator, mut events) = setup_engine(Arc::new(engine));
    orchestrator.answer_plugins(&plugins.host, &link);

    let turn = orchestrator.submit(ask("Réactive le plugin Mail.")).await;
    until_ended(&mut events, &turn).await;
}

#[tokio::test]
async fn the_models_tool_restarts_the_named_plugin_given_up() {
    let mut plugins = mail(true);
    plugins.host.start();
    crash_until_given_up(&mut plugins).await;

    ask_the_model_to_turn_mail_on(&plugins).await;

    assert_eq!(
        state_of(&mut plugins.events, "jarvis.mail").await,
        PluginState::Starting
    );
    assert_eq!(
        state_of(&mut plugins.events, "jarvis.mail").await,
        PluginState::Running
    );
}

#[tokio::test]
async fn the_models_tool_leaves_off_a_plugin_the_user_did_not_turn_on() {
    let plugins = mail(false);
    plugins.host.start();

    ask_the_model_to_turn_mail_on(&plugins).await;

    assert_eq!(plugins.host.list()[0].state, PluginState::Disabled);
}

#[tokio::test]
async fn asking_for_the_plugins_calls_the_listing_tool_which_changes_nothing() {
    let mut mail = plugin("jarvis.mail", "mail", false, Vec::new());
    mail.manifest.engine = Some(
        serde_json::from_value(serde_json::json!({
            "tools": [{
                "name": "mail.read",
                "readOnly": true,
                "label": { "en": "Read a mail", "fr": "Lire un mail" },
            }],
        }))
        .unwrap(),
    );
    let plugins = plugin_host::setup(
        FakeLauncher::with(&[("mail", &["mail.read"])]),
        vec![mail],
        FakePluginStore::default(),
    );
    plugins.host.start();
    let link = PluginLink::default();
    let model = model(vec![
        calls(&[("plugins.list", "{}")]),
        says(&["Tu as la fonction mail, éteinte."]),
    ]);
    let engine = AgentLoop::new(model.clone(), FakeTools::new(&[]), FakeGate::allowing())
        .with_plugins_tool(link.clone());
    let (orchestrator, mut events) = setup_engine(Arc::new(engine));
    orchestrator.answer_plugins(&plugins.host, &link);

    let turn = orchestrator
        .submit(ask("Liste les plugins installés sur ta machine."))
        .await;
    until_ended(&mut events, &turn).await;

    let requests = model.requests();
    assert!(tool_names(&requests[0]).contains(&"plugins.list"));
    let listed = requests[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("the tool's result");
    assert_eq!(
        listed,
        "- mail (off; only the user turns it on, in the settings). Its tools: Read a mail.\n"
    );
    assert_eq!(plugins.host.list()[0].state, PluginState::Disabled);
}
