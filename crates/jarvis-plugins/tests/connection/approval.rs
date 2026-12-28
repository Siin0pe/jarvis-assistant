//! A registered server that asks an approval before a call runs (ADR-0122):
//! only a « oui » on Jarvis's card gives it.

use std::sync::Arc;

use jarvis_plugins::HttpConnector;
use jarvis_protocol::{Decision, Lang, McpConnector, ToolOutcome, TurnId};
use tokio_util::sync::CancellationToken;

use super::fake::{Behaviour, Endpoint, Fake};
use super::{FollowingBrowser, MemoryVault, call, connection, known_client, registered};

/// Calls the tool of a registered server that asks an approval, the call
/// decided as `decision`; its outcome, and the calls the server ran.
async fn call_that_asks_an_approval(
    decision: Option<Decision>,
    arguments: serde_json::Value,
) -> (ToolOutcome, Vec<serde_json::Value>) {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        endpoint: Endpoint::AsksApproval,
        ..Behaviour::default()
    })
    .await;
    let connection = connection(&fake);
    let Ok(origin) = reqwest::Url::parse(&fake.base) else {
        panic!("the fake's address is not one");
    };
    let connector = HttpConnector::new(
        Arc::new(MemoryVault::default()),
        Arc::new(FollowingBrowser::default()),
    )
    .with_registered(registered(origin, Some(known_client())));
    let signed_in = connector.authorize(&connection, Lang::Fr).await;
    assert!(signed_in.is_ok(), "{signed_in:?}");
    let Ok(session) = connector.connect(&connection).await else {
        panic!("the fake refuses the connection");
    };
    let mut call = call(&connection);
    call.decision = decision;
    call.arguments = arguments;
    let result = session
        .call(
            &TurnId::new("turn-1"),
            Lang::Fr,
            &call,
            CancellationToken::new(),
        )
        .await;
    session.stop().await;
    let ran = fake.behaviour.lock().ran.clone();
    (result.outcome, ran)
}

#[tokio::test]
async fn a_yes_on_the_card_answers_the_servers_approval_and_runs_the_call_once() {
    let mail = serde_json::json!({ "to": ["paul@example.com"] });
    let (outcome, ran) = call_that_asks_an_approval(Some(Decision::Ask), mail.clone()).await;
    assert_eq!(outcome, ToolOutcome::Done);
    assert_eq!(ran, [mail]);
}

#[tokio::test]
async fn an_approval_no_card_gave_runs_nothing() {
    for decision in [None, Some(Decision::Allow)] {
        let mail = serde_json::json!({ "to": ["paul@example.com"] });
        let (outcome, ran) = call_that_asks_an_approval(decision, mail).await;
        assert_ne!(outcome, ToolOutcome::Done);
        assert!(ran.is_empty(), "{ran:?}");
    }
}

#[tokio::test]
async fn an_argument_the_card_could_not_show_runs_nothing() {
    let draft = serde_json::json!({ "draftId": "r1" });
    let (outcome, ran) = call_that_asks_an_approval(Some(Decision::Ask), draft).await;
    assert_ne!(outcome, ToolOutcome::Done);
    assert!(ran.is_empty(), "{ran:?}");
}
