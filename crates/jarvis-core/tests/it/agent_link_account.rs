//! A request that needs a mailbox while none is linked (ADR-0134): Jarvis
//! offers to link it, waits for the sign-in however long it takes, then goes
//! on with the request in the same turn.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, text_of, tool_names};
use jarvis_core::{
    AgentLoop, ConnectionHost, ConnectionLink, EventBus, PlanFacts, PlanGate, RegisteredTool,
    Reviewed, Verdict,
};
use jarvis_protocol::mock::{MockChatModel, known_services};
use jarvis_protocol::{
    AttachedServer, CallCard, CallRefusal, CatalogueId, ChatMessage, Command, CommandOutcome,
    ConnectError, Connection, ConnectionId, ConnectionMetadata, ConnectionState, ConnectionStore,
    ConnectionUrl, EngineError, EngineEvent, Lang, MailUse, McpConnector, McpSession, PluginId,
    ProcessExit, ServerHost, StoreError, ToolCall, ToolResult, ToolSpec, Turn, TurnId,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

/// How long the user takes to sign in: longer than any tool may run (30 s).
const SIGN_IN: Duration = Duration::from_secs(50);

/// Gmail as its server offers it: one tool, which writes a draft.
struct Gmail([ToolSpec; 1]);

#[async_trait]
impl McpSession for Gmail {
    fn tools(&self) -> &[ToolSpec] {
        &self.0
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(&self, _: &TurnId, _: Lang, _: &ToolCall, _: CancellationToken) -> ToolResult {
        unreachable!("the fake tools answer the calls")
    }

    async fn stopped(&self) -> ProcessExit {
        std::future::pending().await
    }

    async fn stop(&self) {}
}

/// A server that asks for a sign-in, which the user finishes in
/// [`SIGN_IN`].
#[derive(Default)]
struct Google {
    /// Whether this build has no client for the agenda.
    only_mail: bool,
    signed_in: Mutex<bool>,
}

#[async_trait]
impl McpConnector for Google {
    fn can_sign_in(&self, url: &ConnectionUrl) -> bool {
        !self.only_mail || url.as_str().contains("mail")
    }

    async fn inspect(&self, _: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        Err(ConnectError::AuthorizationRequired)
    }

    async fn connect(&self, _: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        if !*self.signed_in.lock() {
            return Err(ConnectError::AuthorizationRequired);
        }
        Ok(Box::new(Gmail([ToolSpec {
            name: "create_draft".to_owned(),
            description: "Creates a draft".to_owned(),
            input_schema: serde_json::json!({ "type": "object" }),
        }])))
    }

    async fn authorize(&self, _: &Connection, _: Lang) -> Result<(), ConnectError> {
        tokio::time::sleep(SIGN_IN).await;
        *self.signed_in.lock() = true;
        Ok(())
    }

    async fn forget(&self, _: &Connection) -> Result<(), ConnectError> {
        Ok(())
    }
}

/// Gives a connected server's tools to the loop's fake tools.
struct Servers(Arc<FakeTools>);

#[async_trait]
impl ServerHost for Servers {
    async fn attach(&self, server: AttachedServer) -> Result<(), EngineError> {
        let mut tools = self.0.tools.lock();
        for spec in server.session.tools() {
            let tool = RegisteredTool {
                plugin_id: server.owner.clone(),
                spec: spec.clone(),
            };
            tools.push((tool, returns("Draft created.")));
        }
        Ok(())
    }

    async fn detach(&self, _: &PluginId) {}

    async fn stopped(&self, _: &PluginId) -> Option<ProcessExit> {
        std::future::pending().await
    }
}

/// Records nothing on disk.
struct NoStore;

impl ConnectionStore for NoStore {
    fn connections(&self) -> Result<Vec<Connection>, StoreError> {
        Ok(Vec::new())
    }

    fn save_connection(&self, _: &Connection) -> Result<(), StoreError> {
        Ok(())
    }

    fn remove_connection(&self, _: &ConnectionId) -> Result<(), StoreError> {
        Ok(())
    }
}

/// The loop with the connection host, no account linked.
fn unlinked(
    model: &Arc<MockChatModel>,
    gate: &Arc<FakeGate>,
) -> (AgentLoop, ConnectionHost, Arc<FakeTools>) {
    unlinked_from(FakeTools::new(&[]), Google::default(), model, gate)
}

/// [`unlinked`] with `tools` already offered, the accounts being `google`'s.
fn unlinked_from(
    tools: Arc<FakeTools>,
    google: Google,
    model: &Arc<MockChatModel>,
    gate: &Arc<FakeGate>,
) -> (AgentLoop, ConnectionHost, Arc<FakeTools>) {
    let host = ConnectionHost::new(
        Arc::new(google),
        Arc::new(Servers(Arc::clone(&tools))),
        Arc::new(NoStore),
        EventBus::new(),
        Vec::new(),
        Arc::new(known_services()),
    );
    let link = ConnectionLink::default();
    host.answer_tool(&link);
    let engine = agent(model, &tools, gate).with_connections_tool(link);
    (engine, host, tools)
}

fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

const LINK: (&str, &str) = ("connections.link", r#"{"account":"gmail"}"#);

#[tokio::test(start_paused = true)]
async fn the_request_goes_on_in_the_same_turn_once_the_mailbox_is_linked() {
    let answer = "J'ai mis le mail dans tes brouillons Gmail.";
    let model = fakes::model(vec![
        calls(&[LINK]),
        calls(&[("create_draft", r#"{"subject":"Retard"}"#)]),
        says(&[answer]),
    ]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let (engine, _host, tools) = unlinked(&model, &gate);

    let events = run(
        &engine,
        context("Écris un mail pour dire mon retard.", vec![]),
    )
    .await;

    assert_eq!(tools.called(), ["create_draft"]);
    assert_eq!(
        said(&events),
        answer,
        "a draft said a draft is not corrected"
    );
    let requests = model.requests();
    let system = text_of(&requests[0].messages[0]);
    assert!(
        system.contains("Accounts not connected: Google Agenda, Gmail"),
        "{system}"
    );
    assert!(tool_names(&requests[0]).contains(&"connections.link"));
    assert!(!tool_names(&requests[0]).contains(&"create_draft"));
    assert!(
        tool_names(&requests[1]).contains(&"create_draft"),
        "the mailbox's tools join the turn"
    );
    assert!(
        requests[1].messages.iter().any(|message| matches!(
            message,
            ChatMessage::Tool { text, .. } if text.contains("Gmail is linked")
        )),
        "{:?}",
        requests[1].messages
    );
    let system = text_of(&requests[1].messages[0]);
    assert!(system.contains("Gmail (connected)"), "{system}");
    assert!(
        system.contains(
            "Accounts not connected: Google Agenda, Google Drive, Google Sheets, Google Docs, Google Slides, Outlook, Agenda Outlook. "
        ),
        "the prompt no longer says Gmail is to link: {system}"
    );
}

#[tokio::test(start_paused = true)]
async fn with_the_mail_plugin_serving_gmail_is_not_proposed() {
    let model = fakes::model(vec![calls(&[LINK]), says(&["Voilà."])]);
    let gate = Arc::new(FakeGate {
        mail: vec![("mail.list", MailUse::Reads)],
        ..FakeGate::default()
    });
    let (engine, host, tools) = unlinked(&model, &gate);
    let list = RegisteredTool {
        plugin_id: PluginId::new("jarvis.mail"),
        spec: ToolSpec {
            name: "mail.list".to_owned(),
            description: "Lists mails".to_owned(),
            input_schema: serde_json::json!({ "type": "object" }),
        },
    };
    tools.tools.lock().push((list, returns("1 mail")));

    run(&engine, context("Lis mes mails.", vec![])).await;

    assert_eq!(gate.plans(), Vec::<Vec<String>>::new(), "no card");
    assert_eq!(host.list(), []);
    // The call is answered with why, never « already linked ».
    let answered = text_of(model.requests()[1].messages.last().unwrap());
    assert!(answered.contains("turns that function off"), "{answered}");
    let system = text_of(&model.requests()[0].messages[0]);
    assert!(
        system.contains("Accounts not connected: Google Agenda, Google Drive"),
        "{system}"
    );
}

#[tokio::test(start_paused = true)]
async fn not_now_links_nothing() {
    let model = fakes::model(vec![calls(&[LINK]), says(&["D'accord, pas maintenant."])]);
    let gate = Arc::new(FakeGate {
        refuse: vec!["connections.link".to_owned()],
        ..FakeGate::default()
    });
    let (engine, host, tools) = unlinked(&model, &gate);

    let events = run(&engine, context("Lis mes mails.", vec![])).await;

    assert_eq!(host.list(), []);
    assert_eq!(tools.called(), Vec::<String>::new());
    // The request may go on without the account: the model is asked again.
    assert_eq!(model.requests().len(), 2);
    assert_eq!(said(&events), "D'accord, je ne le fais pas.");
}

/// A call that needed no card is refused with the link: the card still read
/// « Pas maintenant », so the request goes on.
#[tokio::test(start_paused = true)]
async fn not_now_goes_on_when_the_plan_held_a_call_the_card_did_not_ask() {
    let plan = calls(&[LINK, ("clock.now", "{}")]);
    let model = fakes::model(vec![plan, says(&["D'accord."])]);
    let gate = Arc::new(FakeGate {
        refuse: vec!["connections.link".to_owned(), "clock.now".to_owned()],
        ..FakeGate::default()
    });
    let clock = FakeTools::new(&[("jarvis.clock", "clock.now", returns("12:00"))]);
    let (engine, _host, tools) = unlinked_from(clock, Google::default(), &model, &gate);

    let events = run(&engine, context("Lis mes mails.", vec![])).await;

    assert_eq!(gate.plans(), [["connections.link", "clock.now"]]);
    assert_eq!(tools.called(), Vec::<String>::new());
    assert_eq!(model.requests().len(), 2);
    assert_eq!(said(&events), "D'accord, je ne le fais pas.");
}

#[tokio::test(start_paused = true)]
async fn a_success_claimed_after_not_now_and_repeated_asks_is_never_said() {
    let answers = vec![
        calls(&[LINK]),
        calls(&[LINK]),
        calls(&[LINK]),
        says(&["C'est fait."]),
    ];
    let model = fakes::model(answers);
    let (engine, _host, _tools) = unlinked(&model, &refusing());

    let events = run(&engine, context("Lis mes mails.", vec![])).await;

    assert_eq!(said(&events), "D'accord, je ne le fais pas.");
    assert_eq!(model.requests()[3].tools, []);
}

/// A turn that asked `request`, whose card to link Gmail the user refused,
/// then answered.
async fn refused_turn(request: &str) -> Turn {
    let model = fakes::model(vec![calls(&[LINK]), says(&["D'accord, pas maintenant."])]);
    let gate = refusing();
    let (engine, _host, _tools) = unlinked(&model, &gate);
    let mut past = context(request, vec![]).turn;
    for event in run(&engine, context(request, vec![])).await {
        match event {
            EngineEvent::ToolRefused(call) => past.tool_calls.push(call),
            EngineEvent::ToolResult { result, .. } => past.tool_results.push(result),
            _ => {}
        }
    }
    past.id = TurnId::new("t8");
    past
}

fn refusing() -> Arc<FakeGate> {
    Arc::new(FakeGate {
        refuse: vec!["connections.link".to_owned()],
        ..FakeGate::default()
    })
}

#[tokio::test(start_paused = true)]
async fn after_not_now_the_next_request_about_mail_opens_no_card() {
    let past = refused_turn("Lis mes mails.").await;
    let answer = "Ta boîte Gmail n'est pas liée. Tu peux la lier depuis Fonctions.";
    let model = fakes::model(vec![calls(&[LINK]), says(&[answer])]);
    let gate = FakeGate::allowing();
    let (engine, host, _tools) = unlinked(&model, &gate);

    let events = run(&engine, context("Et mes derniers mails ?", vec![past])).await;

    assert_eq!(gate.plans(), Vec::<Vec<String>>::new(), "no card");
    assert_eq!(host.list(), []);
    assert_eq!(said(&events), answer);
    let told = &model.requests()[1].messages;
    assert!(
        told.iter().any(|message| matches!(
            message,
            ChatMessage::Tool { text, .. } if text.contains("Do not offer it again")
        )),
        "{told:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn after_not_now_asking_to_link_the_mailbox_opens_no_card_in_the_conversation() {
    let past = refused_turn("Lis mes mails.").await;
    let answer = "Ta boîte Gmail n'est pas liée. Tu peux la lier depuis Fonctions.";
    let model = fakes::model(vec![calls(&[LINK]), says(&[answer])]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let (engine, host, _tools) = unlinked(&model, &gate);

    let events = run(&engine, context("Lie ma boîte mail.", vec![past])).await;

    assert_eq!(gate.plans(), Vec::<Vec<String>>::new(), "no card");
    assert_eq!(host.list(), []);
    assert_eq!(said(&events), answer);
}

#[tokio::test(start_paused = true)]
async fn a_yes_cut_by_stop_counts_more_than_an_older_not_now() {
    let refused = refused_turn("Lis mes mails.").await;
    let mut cut = refused.clone();
    cut.id = TurnId::new("t8b");
    cut.tool_results.clear();
    let model = fakes::model(vec![calls(&[LINK]), says(&["Voilà."])]);
    let gate = FakeGate::allowing();
    let (engine, _host, _tools) = unlinked(&model, &gate);

    run(
        &engine,
        context("Et mes derniers mails ?", vec![refused, cut]),
    )
    .await;

    assert_eq!(gate.plans(), [["connections.link"]]);
}

#[tokio::test(start_paused = true)]
async fn a_card_refused_for_the_mailbox_leaves_the_agenda_to_offer() {
    let past = refused_turn("Lis mes mails.").await;
    let agenda = ("connections.link", r#"{"account":"google_calendar"}"#);
    let model = fakes::model(vec![calls(&[agenda]), says(&["Voilà."])]);
    let gate = FakeGate::allowing();
    let (engine, _host, _tools) = unlinked(&model, &gate);

    run(&engine, context("Qu'ai-je demain ?", vec![past])).await;

    assert_eq!(gate.plans(), [["connections.link"]]);
}

#[tokio::test(start_paused = true)]
async fn after_not_now_the_same_turn_opens_no_second_card() {
    let model = fakes::model(vec![calls(&[LINK]), calls(&[LINK]), says(&["D'accord."])]);
    let gate = refusing();
    let (engine, _host, _tools) = unlinked(&model, &gate);

    run(&engine, context("Lie ma boîte mail.", vec![])).await;

    assert_eq!(gate.plans(), [["connections.link"]]);
}

#[tokio::test(start_paused = true)]
async fn the_wait_for_the_sign_in_is_shown_once_its_page_is_open() {
    let model = fakes::model(vec![calls(&[LINK]), says(&["Voilà."])]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let (engine, _host, _tools) = unlinked(&model, &gate);

    let events = run(&engine, context("Lis mes mails.", vec![])).await;

    let shown: Vec<&EngineEvent> = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                EngineEvent::ToolUse(_)
                    | EngineEvent::ToolAwaitsUser(_)
                    | EngineEvent::ToolResult { .. }
            )
        })
        .collect();
    let [
        EngineEvent::ToolUse(_),
        EngineEvent::ToolAwaitsUser(text),
        EngineEvent::ToolResult { .. },
    ] = shown[..]
    else {
        panic!("{shown:?}");
    };
    assert_eq!(
        text,
        "J'attends que tu te connectes à Gmail dans ton navigateur. Pour ne plus attendre, \
         dis « Jarvis, stop »."
    );
}

#[tokio::test(start_paused = true)]
async fn the_only_account_linked_in_the_turn_can_be_asked_again_with_no_card_nor_failure() {
    let model = fakes::model(vec![
        calls(&[LINK]),
        calls(&[LINK]),
        calls(&[LINK]),
        says(&["Ta boîte est liée."]),
    ]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let google = Google {
        only_mail: true,
        ..Google::default()
    };
    let (engine, _host, _tools) = unlinked_from(FakeTools::new(&[]), google, &model, &gate);

    let events = run(&engine, context("Connecte mon mail.", vec![])).await;

    assert_eq!(
        gate.plans(),
        [["connections.link"]],
        "the other calls reach no card"
    );
    assert_eq!(said(&events), "Ta boîte est liée.", "the turn goes on");
    assert!(!tool_names(&model.requests()[1]).contains(&"connections.link"));
}

/// Links Gmail from « Fonctions » while the user answers the first card.
struct LinkedMeanwhile(ConnectionHost);

#[async_trait]
impl PlanGate for LinkedMeanwhile {
    async fn review(
        &self,
        _: &TurnId,
        calls: Vec<ToolCall>,
        _: &PlanFacts<'_>,
        _: &CancellationToken,
    ) -> Vec<Reviewed> {
        link_in_settings(&self.0).await;
        let allowed = |call| Reviewed {
            call,
            verdict: Verdict::Allow,
        };
        calls.into_iter().map(allowed).collect()
    }
}

/// Adds Gmail and signs in, as « Fonctions » does, until it is connected.
async fn link_in_settings(host: &ConnectionHost) {
    let listed = host.try_handle(Command::ConnectionCatalogue).await;
    let Ok(CommandOutcome::ConnectionCatalogue { entries }) = listed else {
        panic!("no catalogue");
    };
    let gmail = entries
        .into_iter()
        .find(|entry| entry.id == CatalogueId::new("gmail"))
        .expect("Gmail is in the catalogue");
    host.add(gmail.connection_name, gmail.url, Some(gmail.publisher))
        .await
        .expect("added");
    let id = host.list()[0].connection.id().clone();
    host.connect(&id).await.expect("connecting");
    while !matches!(host.list()[0].state, ConnectionState::Connected { .. }) {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn an_account_linked_in_the_settings_meanwhile_joins_the_turn_with_no_card() {
    let model = fakes::model(vec![
        calls(&[("ui.show", r#"{"title":"Mails","text":"Je regarde."}"#)]),
        calls(&[LINK]),
        says(&["Voilà."]),
    ]);
    let (_, host, tools) = unlinked(&model, &FakeGate::allowing());
    let link = ConnectionLink::default();
    host.answer_tool(&link);
    let gate = Arc::new(LinkedMeanwhile(host));
    let engine = AgentLoop::new(model.clone(), tools.clone(), gate).with_connections_tool(link);

    run(&engine, context("Lis mes mails.", vec![])).await;

    let requests = model.requests();
    assert!(!tool_names(&requests[1]).contains(&"create_draft"));
    assert!(tool_names(&requests[2]).contains(&"create_draft"));
}

#[tokio::test(start_paused = true)]
async fn a_turn_stopped_while_the_user_signs_in_ends_at_once() {
    use futures::StreamExt as _;
    use jarvis_protocol::{Engine as _, TurnStatus};

    let model = fakes::model(vec![calls(&[LINK]), says(&["jamais dit"])]);
    let gate = Arc::new(FakeGate {
        confirm: true,
        ..FakeGate::default()
    });
    let (engine, _host, _tools) = unlinked(&model, &gate);
    let cancel = CancellationToken::new();
    let mut events = engine.run_turn(context("Lis mes mails.", vec![]), cancel.clone());
    while !matches!(events.next().await, Some(EngineEvent::ToolUse(_))) {}
    let started = tokio::time::Instant::now();
    cancel.cancel();
    let mut last = None;
    while let Some(event) = events.next().await {
        last = Some(event);
    }
    assert!(
        matches!(
            last,
            Some(EngineEvent::Done {
                status: TurnStatus::Interrupted,
                ..
            })
        ),
        "{last:?}"
    );
    assert!(started.elapsed() < SIGN_IN, "the sign-in is not waited for");
}
