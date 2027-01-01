//! The real gate's card for `connections.add` when a search of the turn
//! found its server (ADR-0238): the card's fields come from the search,
//! with no « toujours » and no spoken « oui ».

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::permissions as support;

use std::collections::HashMap;
use std::time::Duration;

use jarvis_core::{Cards, PlanFacts, PlanGate, Reviewed, SpokenAnswer};
use jarvis_protocol::{
    AlwaysOffer, CORE_PLUGIN, ConnectionCard, ConnectionText, ConnectionUrl, Decision, Event,
    EventEnvelope, FoundServer, Lang, PermissionRequest, PluginId, ServerOrigin, ToolCall,
    ToolCallId, TurnId, UserDecision,
};
use support::{allowing, setup};
use tokio::sync::broadcast::Receiver;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

const MCP: &str = "https://mcp.notion.com/mcp";

fn notion(official: bool) -> ConnectionCard {
    ConnectionCard {
        service: ConnectionText::new("Notion").expect("a service"),
        server: FoundServer {
            url: ConnectionUrl::parse(MCP).expect("a url"),
            publisher: "notion.com".to_owned(),
            origin: ServerOrigin::Registry,
            official,
        },
    }
}

async fn next_request(events: &mut Receiver<EventEnvelope>) -> PermissionRequest {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::PermissionRequest { request } = events.recv().await.unwrap().event {
                return request;
            }
        }
    })
    .await
    .expect("no card")
}

/// The card of `connections.add { url }` when `found` names the server a
/// search of the turn found.
async fn card(
    found: &[ConnectionCard],
) -> (support::Setup, PermissionRequest, JoinHandle<Vec<Reviewed>>) {
    let mut s = setup(vec![], allowing(&["connections.add"])).await;
    let gate = s.gate.clone();
    let found = found.to_vec();
    let review = tokio::spawn(async move {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: "connections.add".to_owned(),
            arguments: serde_json::json!({ "url": MCP }),
            decision: None,
            summary: None,
            label: None,
        };
        let facts = PlanFacts {
            lang: Lang::Fr,
            untrusted_sources: &[],
            settings_now: &HashMap::new(),
            plugins_off: &HashMap::new(),
            named: &HashMap::new(),
            earlier_ids: &[],
            found: &found,
        };
        let cancel = CancellationToken::new();
        gate.review(&TurnId::new("t1"), vec![call], &facts, &cancel)
            .await
    });
    let request = next_request(&mut s.events).await;
    (s, request, review)
}

#[tokio::test]
async fn a_found_server_fills_the_card_and_only_a_click_adds_it() {
    let found = notion(true);
    let (s, request, review) = card(std::slice::from_ref(&found)).await;
    assert_eq!(request.always, AlwaysOffer::Never);
    assert!(!request.spoken_yes, "a connection is added by a click only");
    let planned = &request.plan.calls[0];
    assert_eq!(planned.connection.as_ref(), Some(&found));
    assert_eq!(planned.summary, "Ajouter la connexion Notion");
    assert_eq!(planned.value.as_deref(), Some(MCP));
    assert_eq!(planned.call.decision, Some(Decision::Ask));
    assert_eq!(planned.always, AlwaysOffer::Never);
    assert_eq!(
        s.gate.decide_open(
            &TurnId::new("t1"),
            UserDecision::AllowOnce,
            std::slice::from_ref(&request.plan.id),
        ),
        SpokenAnswer::OnScreenOnly
    );
    review.abort();
}

#[tokio::test]
async fn an_unofficial_server_keeps_its_warning_information_on_the_card() {
    let found = notion(false);
    let (_, request, review) = card(std::slice::from_ref(&found)).await;
    let planned = &request.plan.calls[0];
    let connection = planned.connection.as_ref().expect("the found server");
    assert!(!connection.server.official, "the card warns of it");
    assert_eq!(connection.server.publisher, "notion.com");
    assert_eq!(connection.server.url.as_str(), MCP);
    assert_eq!(connection.server.origin, ServerOrigin::Registry);
    assert_eq!(request.always, AlwaysOffer::Never);
    assert!(!request.spoken_yes);
    review.abort();
}

#[tokio::test]
async fn an_address_the_user_gave_keeps_the_plain_card() {
    let (_, request, review) = card(&[]).await;
    let planned = &request.plan.calls[0];
    assert_eq!(planned.connection, None);
    assert!(
        planned
            .summary
            .starts_with("Ajouter la connexion mcp.notion.com."),
        "{}",
        planned.summary
    );
    review.abort();
}
