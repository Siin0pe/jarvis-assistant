//! An account of the catalogue linked for a request (ADR-0134): the call
//! ends once the sign-in did, reuses the connection recorded, and says why
//! an account is not linked.

use jarvis_protocol::{CORE_PLUGIN, Decision, PluginId, ToolCall, ToolCallId};
use tokio::sync::Notify;

use super::*;
use crate::account_tool::{CONNECTIONS_LINK, start};
use crate::connections_tool::ConnectionLink;

fn link_call(account: &str, decision: Decision) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: CONNECTIONS_LINK.to_owned(),
        arguments: serde_json::json!({ "account": account }),
        decision: Some(decision),
        summary: None,
        label: None,
    }
}

/// Links the account of `call` through `link`, to the end.
async fn run(link: &ConnectionLink, call: &ToolCall) -> Result<String, String> {
    start(link, call).await?.ended().await
}

fn bound(setup: &Setup) -> ConnectionLink {
    let link = ConnectionLink::default();
    setup.host.answer_tool(&link);
    link
}

/// Links Gmail through `link`, within 5 s.
async fn link_gmail(link: &ConnectionLink) -> Result<String, String> {
    let call = link_call("gmail", Decision::Ask);
    tokio::time::timeout(Duration::from_secs(5), run(link, &call))
        .await
        .expect("the call ends")
}

#[tokio::test]
async fn the_model_learns_the_address_of_a_connected_account() {
    let address = jarvis_protocol::AccountAddress::parse("me@example.com");
    let setup = setup(
        Script {
            account: address.clone(),
            ..Script::default()
        },
        Vec::new(),
    );
    let link = bound(&setup);
    assert!(link_gmail(&link).await.is_ok());
    let known = link.known();
    assert!(known[0].connected);
    assert_eq!(known[0].account, address);
}

fn linkable(link: &ConnectionLink) -> Vec<CatalogueId> {
    link.linkable()
        .iter()
        .map(|account| account.id.clone())
        .collect()
}

fn gmail_recorded() -> Connection {
    let gmail = known_services()
        .servers
        .into_iter()
        .find(|known| known.entry.id == CatalogueId::new("gmail"))
        .unwrap()
        .entry;
    Connection::Online {
        id: ConnectionId::new("mail-1"),
        name: gmail.connection_name,
        url: gmail.url,
        publisher: Some(gmail.publisher),
    }
}

fn asks_sign_in() -> Script {
    Script {
        asks_sign_in: true,
        ..Script::default()
    }
}

#[tokio::test]
async fn linking_ends_once_the_user_signed_in_and_the_tools_are_there() {
    let hold = Arc::new(Notify::new());
    let mut setup = setup(
        Script {
            hold_sign_in: Some(Arc::clone(&hold)),
            ..asks_sign_in()
        },
        Vec::new(),
    );
    let link = bound(&setup);
    assert_eq!(
        linkable(&link),
        [
            CatalogueId::new("google_calendar"),
            CatalogueId::new("gmail"),
            CatalogueId::new("google_drive"),
            CatalogueId::new("google_sheets"),
            CatalogueId::new("google_docs"),
            CatalogueId::new("google_slides"),
            CatalogueId::new("outlook"),
            CatalogueId::new("outlook_calendar"),
        ]
    );
    let waiting = tokio::spawn({
        let link = link.clone();
        async move { link_gmail(&link).await }
    });
    let id = loop {
        if let Event::ConnectionState {
            connection_id,
            state: ConnectionState::Authorizing,
        } = setup.events.recv().await.unwrap().event
        {
            break connection_id;
        }
    };
    assert!(!waiting.is_finished(), "the sign-in page is still open");
    assert!(setup.servers.attached.lock().is_empty());

    hold.notify_one();
    let said = waiting.await.unwrap().unwrap();
    assert!(said.contains("Gmail is linked"), "{said}");
    assert!(said.contains("not sent"), "{said}");
    assert_eq!(setup.servers.attached.lock().len(), 1, "its tools joined");
    let listed = setup.host.list();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].connection.id(), &id);
    assert_eq!(listed[0].connection.name().as_str(), "Gmail");
    assert_eq!(
        linkable(&link),
        [
            CatalogueId::new("google_calendar"),
            CatalogueId::new("google_drive"),
            CatalogueId::new("google_sheets"),
            CatalogueId::new("google_docs"),
            CatalogueId::new("google_slides"),
            CatalogueId::new("outlook"),
            CatalogueId::new("outlook_calendar"),
        ]
    );
}

#[tokio::test]
async fn an_account_recorded_but_signed_out_is_signed_in_again_not_added_twice() {
    let setup = setup(asks_sign_in(), vec![gmail_recorded()]);
    let link = bound(&setup);
    link_gmail(&link).await.unwrap();
    assert_eq!(setup.host.list().len(), 1);
    assert_eq!(setup.connector.0.lock().authorizations, 1);
    // Linked already: nothing opens again.
    link_gmail(&link).await.unwrap();
    assert_eq!(setup.connector.0.lock().authorizations, 1);
}

#[tokio::test]
async fn the_silent_attempt_of_the_start_gives_way_to_the_sign_in() {
    let setup = setup(asks_sign_in(), vec![gmail_recorded()]);
    let link = bound(&setup);
    // Its task has not run yet when the user links the account.
    setup.host.start();
    link_gmail(&link).await.unwrap();
    assert_eq!(setup.connector.0.lock().authorizations, 1);
}

#[tokio::test]
async fn a_sign_in_refused_says_so_and_the_account_stays_to_link() {
    let setup = setup(
        Script {
            refuses_sign_in: true,
            ..asks_sign_in()
        },
        Vec::new(),
    );
    let link = bound(&setup);
    let said = link_gmail(&link).await.unwrap_err();
    assert!(said.contains("Gmail is not linked"), "{said}");
    assert!(said.contains("sign-in was refused"), "{said}");
    assert!(linkable(&link).contains(&CatalogueId::new("gmail")));
}

#[tokio::test]
async fn disconnecting_in_the_settings_ends_the_wait() {
    let mut setup = setup(
        Script {
            hold_sign_in: Some(Arc::new(Notify::new())),
            ..asks_sign_in()
        },
        vec![gmail_recorded()],
    );
    let link = bound(&setup);
    let waiting = tokio::spawn(async move { link_gmail(&link).await });
    let id = ConnectionId::new("mail-1");
    states_until(&mut setup.events, &id, |state| {
        *state == ConnectionState::Authorizing
    })
    .await;
    setup.host.disconnect(&id).await.unwrap();
    let said = waiting.await.unwrap().unwrap_err();
    assert!(said.contains("stopped it"), "{said}");
}

#[tokio::test]
async fn an_account_is_not_linked_without_the_users_yes_nor_a_client() {
    let mut without_gmail = asks_sign_in();
    without_gmail.no_client_for = gmail_recorded().url().cloned();
    let setup = setup(without_gmail, Vec::new());
    let link = bound(&setup);
    assert_eq!(
        linkable(&link),
        [
            CatalogueId::new("google_calendar"),
            CatalogueId::new("google_drive"),
            CatalogueId::new("google_sheets"),
            CatalogueId::new("google_docs"),
            CatalogueId::new("google_slides"),
            CatalogueId::new("outlook"),
            CatalogueId::new("outlook_calendar"),
        ]
    );
    assert!(link_gmail(&link).await.is_err(), "no client for Gmail");
    let unasked = link_call("google_calendar", Decision::Allow);
    assert!(run(&link, &unasked).await.is_err(), "no card was answered");
    assert_eq!(setup.host.list(), []);
}

#[tokio::test]
async fn a_sign_in_left_open_gives_way_to_the_one_asked_again() {
    let hold = Arc::new(Notify::new());
    let mut setup = setup(
        Script {
            hold_sign_in: Some(Arc::clone(&hold)),
            ..asks_sign_in()
        },
        vec![gmail_recorded()],
    );
    let link = bound(&setup);
    let id = ConnectionId::new("mail-1");
    let page_closed = tokio::spawn({
        let link = link.clone();
        async move { link_gmail(&link).await }
    });
    let authorizing = |state: &ConnectionState| *state == ConnectionState::Authorizing;
    states_until(&mut setup.events, &id, authorizing).await;
    // The turn is stopped, its page closed; the user asks again.
    page_closed.abort();
    let again = tokio::spawn(async move { link_gmail(&link).await });
    states_until(&mut setup.events, &id, authorizing).await;
    hold.notify_one();
    again.await.unwrap().unwrap();
    assert_eq!(
        setup.connector.0.lock().authorizations,
        2,
        "the page opens again"
    );
}

#[tokio::test(start_paused = true)]
async fn the_turn_does_not_wait_forever_for_a_sign_in_that_never_ends() {
    let setup = setup(
        Script {
            hold_sign_in: Some(Arc::new(Notify::new())),
            ..asks_sign_in()
        },
        Vec::new(),
    );
    let link = bound(&setup);
    let started = tokio::time::Instant::now();
    let said = run(&link, &link_call("gmail", Decision::Ask))
        .await
        .unwrap_err();
    assert!(said.contains("not linked yet"), "{said}");
    assert_eq!(started.elapsed().as_secs(), 11 * 60);
}

#[tokio::test]
async fn google_agenda_and_outlook_calendar_link_side_by_side() {
    let setup = setup(asks_sign_in(), Vec::new());
    let link = bound(&setup);
    let google = run(&link, &link_call("google_calendar", Decision::Ask))
        .await
        .unwrap();
    let outlook = run(&link, &link_call("outlook_calendar", Decision::Ask))
        .await
        .unwrap();
    assert!(google.contains("Google Agenda is linked"), "{google}");
    assert!(outlook.contains("Agenda Outlook is linked"), "{outlook}");
    let listed = setup.host.list();
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .all(|info| matches!(info.state, ConnectionState::Connected { .. }))
    );
    assert!(!linkable(&link).contains(&CatalogueId::new("google_calendar")));
    assert!(!linkable(&link).contains(&CatalogueId::new("outlook_calendar")));
}
