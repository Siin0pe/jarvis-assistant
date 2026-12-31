//! A plugin given up is shown in a notice, never said. `plugins.enable` serves
//! « réactive le plugin Mail » and `plugins.list` « liste les plugins
//! installés ». A plugin the user left off is named in the system prompt, and
//! `plugins.enable` turns it on only after the user's « oui » on a card.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::mcp;
use crate::support::orchestrator as support;
use crate::support::plugin_host;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, MockChatModel, calls, model, returns, says, text_of, tool_names};
use jarvis_core::{AgentLoop, PluginLink};
use jarvis_protocol::{ChatMessage, Event, Localized, PluginId, PluginState};
use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{next, notice_of, plugin, state_of};
use support::{ask, setup, setup_engine, until_ended, wake};

const GIVEN_UP: &str = "La fonction mail ne répond plus, je l'ai coupée.";

fn mail(enabled: bool) -> plugin_host::Setup {
    plugin_host::setup(
        FakeLauncher::with(&[("mail", &["mail.read"])]),
        vec![plugin("jarvis.mail", "mail", enabled, Vec::new())],
        FakePluginStore::default(),
    )
}

/// Waits for `jarvis.<name>` to run, then crashes it until it is given up.
async fn crash_until_given_up(s: &mut plugin_host::Setup, name: &str) {
    let id = format!("jarvis.{name}");
    assert_eq!(state_of(&mut s.events, &id).await, PluginState::Starting);
    for _ in 0..3 {
        assert_eq!(state_of(&mut s.events, &id).await, PluginState::Running);
        s.launcher.crash(name, "boom");
        state_of(&mut s.events, &id).await;
    }
    assert_eq!(state_of(&mut s.events, &id).await, PluginState::Running);
    s.launcher.crash(name, "boom");
    assert!(matches!(
        state_of(&mut s.events, &id).await,
        PluginState::Failed { .. }
    ));
}

#[tokio::test]
async fn a_plugin_given_up_is_shown_not_said_and_its_notice_closed_once_on_again() {
    let mut plugins = mail(true);
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    s.orchestrator
        .answer_plugins(&plugins.host, &PluginLink::default());
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    plugins.host.start();
    crash_until_given_up(&mut plugins, "mail").await;
    let shown = notice_of(&mut plugins.events).await;
    assert_eq!(shown.text, GIVEN_UP);
    assert!(!shown.spoken, "even while a conversation is on");

    plugins
        .host
        .enable(&PluginId::new("jarvis.mail"))
        .await
        .unwrap();
    let closed = next(&mut plugins.events, |event| match event {
        Event::NoticeClosed { id } => Some(id),
        _ => None,
    })
    .await;
    assert_eq!(closed, shown.id);
    crash_until_given_up(&mut plugins, "mail").await;
    assert_eq!(notice_of(&mut plugins.events).await.text, GIVEN_UP);
}

#[tokio::test]
async fn each_plugin_given_up_keeps_its_own_notice_to_close() {
    let mut plugins = plugin_host::setup(
        FakeLauncher::with(&[("mail", &["mail.read"]), ("notes", &["notes.read"])]),
        vec![
            plugin("jarvis.mail", "mail", true, Vec::new()),
            plugin("jarvis.notes", "notes", false, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    plugins.host.start();
    crash_until_given_up(&mut plugins, "mail").await;
    let mail_notice = notice_of(&mut plugins.events).await;
    let notes = PluginId::new("jarvis.notes");
    plugins.host.enable(&notes).await.unwrap();
    crash_until_given_up(&mut plugins, "notes").await;
    notice_of(&mut plugins.events).await;

    plugins
        .host
        .enable(&PluginId::new("jarvis.mail"))
        .await
        .unwrap();

    let closed = next(&mut plugins.events, |event| match event {
        Event::NoticeClosed { id } => Some(id),
        _ => None,
    })
    .await;
    assert_eq!(closed, mail_notice.id);
}

/// Asks the model to turn Mail on, and waits for its turn to end.
async fn ask_the_model_to_turn_mail_on(plugins: &plugin_host::Setup) {
    let link = PluginLink::default();
    let model = model(vec![
        calls(&[("plugins.enable", r#"{"plugin":"jarvis.mail"}"#)]),
        says(&["C'est fait."]),
    ]);
    let engine = AgentLoop::new(model, FakeTools::new(&[]), FakeGate::allowing())
        .with_plugins_tool(link.clone());
    let (orchestrator, mut events) = setup_engine(Arc::new(engine));
    orchestrator.answer_plugins(&plugins.host, &link);

    let turn = orchestrator
        .submit(ask("Réactive le plugin Mail."))
        .await
        .unwrap();
    until_ended(&mut events, &turn).await;
}

#[tokio::test]
async fn the_models_tool_restarts_the_named_plugin_given_up() {
    let mut plugins = mail(true);
    plugins.host.start();
    crash_until_given_up(&mut plugins, "mail").await;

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
async fn the_models_tool_leaves_off_a_plugin_the_user_did_not_allow_on_a_card() {
    let plugins = mail(false);
    plugins.host.start();

    ask_the_model_to_turn_mail_on(&plugins).await;

    assert_eq!(plugins.host.list()[0].state, PluginState::Disabled);
}

/// Jarvis with `plugin_on` or not, a plugin that writes files.
fn files(plugin_on: bool) -> plugin_host::Setup {
    let mut files = plugin("jarvis.files", "files", plugin_on, Vec::new());
    files.manifest.plugin.description = Localized::new("Écrit des fichiers.");
    plugin_host::setup(
        FakeLauncher::with(&[("files", &["files.write"])]),
        vec![files],
        FakePluginStore::default(),
    )
}

/// Asks for a file with `answers` scripted, through `tools` and `gate`;
/// gives the model, once the turn ended.
async fn ask_for_a_file(
    plugins: &plugin_host::Setup,
    answers: Vec<fakes::Answer>,
    tools: Arc<FakeTools>,
    gate: Arc<FakeGate>,
) -> Arc<MockChatModel> {
    let link = PluginLink::default();
    let model = model(answers);
    let engine = AgentLoop::new(model.clone(), tools, gate).with_plugins_tool(link.clone());
    let (orchestrator, mut events) = setup_engine(Arc::new(engine));
    orchestrator.answer_plugins(&plugins.host, &link);

    let turn = orchestrator
        .submit(ask("Écris ma liste de courses dans un fichier."))
        .await
        .unwrap();
    until_ended(&mut events, &turn).await;
    model
}

/// The model turns the files plugin on, then says so.
fn turns_files_on() -> Vec<fakes::Answer> {
    vec![
        calls(&[("plugins.enable", r#"{"plugin":"jarvis.files"}"#)]),
        says(&["La fonction est activée, redemande-moi le fichier."]),
    ]
}

/// The tool result the model read after its call.
fn tool_result(model: &MockChatModel) -> String {
    model.requests()[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("the tool's result")
}

#[tokio::test]
async fn a_plugin_left_off_is_offered_in_the_prompt_and_turned_on_after_the_users_yes() {
    let plugins = files(false);
    plugins.host.start();
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });

    let model = ask_for_a_file(
        &plugins,
        turns_files_on(),
        FakeTools::new(&[]),
        gate.clone(),
    )
    .await;

    let system = text_of(&model.requests()[0].messages[0]);
    assert!(
        system.contains("never say you cannot; call plugins.enable with its id"),
        "{system}"
    );
    assert!(
        system.contains("\n- jarvis.files: Écrit des fichiers\n"),
        "{system}"
    );
    assert_eq!(*gate.plugins_off.lock(), ["files"], "the card names it");
    assert_eq!(plugins.host.list()[0].state, PluginState::Running);
    assert_eq!(
        tool_result(&model),
        "The files plugin is now on and its tools are available. Continue the user's request now."
    );
}

#[tokio::test]
async fn enabling_a_plugin_off_refreshes_the_turns_tools_and_resumes_the_request() {
    let mut files_plugin = plugin("jarvis.files", "files", false, Vec::new());
    files_plugin.manifest.plugin.description = Localized::new("Écrit des fichiers.");
    let launcher = FakeLauncher::with(&[("files", &["files.write"])]);
    let registry = Arc::new(jarvis_core::ToolRegistry::new(launcher));
    let link = PluginLink::default();
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let scripted = model(vec![
        calls(&[("plugins.enable", r#"{"plugin":"jarvis.files"}"#)]),
        calls(&[(
            "files.write",
            r#"{"path":"documents/courses.txt","content":"lait, pain"}"#,
        )]),
        says(&["C'est écrit dans tes documents."]),
    ]);
    let engine = Arc::new(
        AgentLoop::new(scripted.clone(), registry.clone(), gate.clone())
            .with_plugins_tool(link.clone()),
    );
    let host = jarvis_core::PluginHost::new(
        engine.clone(),
        registry,
        jarvis_core::EventBus::new(),
        Arc::new(FakePluginStore::default()),
        Arc::new(|| true),
        vec![files_plugin],
    );
    host.start();
    let (orchestrator, mut events) = setup_engine(engine);
    orchestrator.answer_plugins(&host, &link);

    let turn = orchestrator
        .submit(ask("Écris ma liste de courses dans un fichier."))
        .await
        .unwrap();
    until_ended(&mut events, &turn).await;

    let requests = scripted.requests();
    assert_eq!(requests.len(), 3);
    assert!(
        !tool_names(&requests[0]).contains(&"files.write"),
        "off before plugins.enable"
    );
    assert!(
        tool_names(&requests[1]).contains(&"files.write"),
        "available in the same turn right after plugins.enable: {:?}",
        tool_names(&requests[1])
    );
    let results: Vec<&str> = requests[2]
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), 2, "plugins.enable then files.write ran");
    assert_eq!(results[1], "ran files.write", "files.write actually ran");
    assert_eq!(*gate.plugins_off.lock(), ["files"]);
    assert_eq!(host.list()[0].state, PluginState::Running);
}

#[tokio::test]
async fn a_plugin_enable_that_fails_to_start_reports_the_error_and_adds_no_tools() {
    let mut files_plugin = plugin("jarvis.files", "files", false, Vec::new());
    files_plugin.manifest.plugin.description = Localized::new("Écrit des fichiers.");
    let launcher = FakeLauncher::with(&[("files", &["files.write"])]);
    launcher.refuse.lock().insert("files".to_owned(), 4);
    let plugins = plugin_host::setup(launcher, vec![files_plugin], FakePluginStore::default());
    plugins.host.start();
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });

    let model = ask_for_a_file(&plugins, turns_files_on(), FakeTools::new(&[]), gate).await;

    assert!(
        matches!(plugins.host.list()[0].state, PluginState::Failed { .. }),
        "{:?}",
        plugins.host.list()
    );
    assert!(
        tool_result(&model).contains("the files plugin could not start"),
        "{}",
        tool_result(&model)
    );
    assert!(!tool_names(&model.requests()[1]).contains(&"files.write"));
}

#[tokio::test]
async fn an_unknown_plugin_id_lists_the_plugins() {
    let plugins = files(false);
    plugins.host.start();
    let model = ask_for_a_file(
        &plugins,
        vec![
            calls(&[("plugins.enable", r#"{"plugin":"nope"}"#)]),
            says(&["Je ne connais pas ce plugin."]),
        ],
        FakeTools::new(&[]),
        FakeGate::allowing(),
    )
    .await;
    assert!(
        tool_result(&model).contains("no such plugin; the plugins are: jarvis.files"),
        "{}",
        tool_result(&model)
    );
}

#[tokio::test]
async fn a_plugin_left_off_stays_off_without_the_users_yes() {
    let plugins = files(false);
    plugins.host.start();
    let gate = FakeGate::allowing();

    let model = ask_for_a_file(
        &plugins,
        turns_files_on(),
        FakeTools::new(&[]),
        gate.clone(),
    )
    .await;

    assert_eq!(*gate.plugins_off.lock(), ["files"]);
    assert_eq!(plugins.host.list()[0].state, PluginState::Disabled);
    assert!(
        tool_result(&model).contains("the files plugin is off and the user did not turn it on"),
        "{}",
        tool_result(&model)
    );
}

#[tokio::test]
async fn with_the_plugin_on_a_file_request_writes_the_file() {
    let plugins = files(true);
    plugins.host.start();
    let tools = FakeTools::new(&[(
        "jarvis.files",
        "files.write",
        returns("documents/courses.txt written"),
    )]);
    let answers = vec![
        calls(&[(
            "files.write",
            r#"{"path":"documents/courses.txt","content":"lait, pain"}"#,
        )]),
        says(&["C'est écrit dans tes documents."]),
    ];

    let model = ask_for_a_file(&plugins, answers, tools.clone(), FakeGate::allowing()).await;

    assert_eq!(tools.called(), ["files.write"]);
    let system = text_of(&model.requests()[0].messages[0]);
    assert!(!system.contains("Plugins installed but off"), "{system}");
}

#[tokio::test]
async fn asking_for_the_plugins_calls_the_listing_tool_which_changes_nothing() {
    let mut mail = plugin("jarvis.mail", "mail", false, Vec::new());
    mail.manifest.engine = Some(
        serde_json::from_value(serde_json::json!({
            "tools": [{
                "name": "mail.read",
                "effect": {
                    "changes": false,
                    "reversible": true,
                    "leaves": false,
                    "ask": "never",
                },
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
        .await
        .unwrap();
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
        "- mail (jarvis.mail, off; plugins.enable asks the user to turn it on). Its tools: Read a mail.\n"
    );
    assert_eq!(plugins.host.list()[0].state, PluginState::Disabled);
}
