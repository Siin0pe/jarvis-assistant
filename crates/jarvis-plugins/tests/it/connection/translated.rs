//! Real [`HttpConnector`] + `RmcpSession` against fake Google Docs and
//! Google Slides MCP servers over Streamable HTTP (ADR-0148): the compound
//! write tools are never offered, the narrow actions translate right before
//! sending, Google's approval form is still answered after translation, and
//! the file's title comes from its read tool.

use std::sync::Arc;

use jarvis_plugins::{HttpConnector, google_servers};
use jarvis_protocol::{
    CallObject, Decision, Lang, McpConnector, McpSession, ToolCall, ToolCallId, ToolOutcome, TurnId,
};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::fake::{Behaviour, Endpoint, Fake, MetadataReply};
use super::{FollowingBrowser, MemoryVault, connection, known_client};

fn docs_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "read_doc",
            "description": "Reads a document.",
            "inputSchema": {
                "type": "object",
                "properties": { "documentId": {}, "commentsIncluded": {}, "suggestionsViewMode": {} },
            },
        }),
        json!({
            "name": "update_doc",
            "description": "Batch updates a document.",
            "inputSchema": {
                "type": "object",
                "properties": { "documentId": {}, "requests": {} },
            },
        }),
    ]
}

async fn docs_session(
    metadata: MetadataReply,
) -> (Fake, Box<dyn McpSession>, jarvis_protocol::Connection) {
    translated_session("docsmcp.googleapis.com", docs_tools(), "read_doc", metadata).await
}

async fn translated_session(
    host: &str,
    tools: Vec<Value>,
    lookup_tool: &'static str,
    metadata: MetadataReply,
) -> (Fake, Box<dyn McpSession>, jarvis_protocol::Connection) {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        endpoint: Endpoint::AsksApproval,
        tools,
        metadata_tool: Some(lookup_tool),
        metadata,
        ..Behaviour::default()
    })
    .await;
    let conn = connection(&fake);
    let Ok(origin) = reqwest::Url::parse(&fake.base) else {
        panic!("the fake's address is not an origin");
    };
    let Some(mut server) = google_servers()
        .into_iter()
        .find(|server| server.origin.host_str() == Some(host))
    else {
        panic!("{host} is missing from google_servers()");
    };
    server.origin = origin;
    server.client = Some(known_client());
    let connector = HttpConnector::new(
        Arc::new(MemoryVault::default()),
        Arc::new(FollowingBrowser::default()),
    )
    .with_registered(vec![server]);
    let signed_in = connector.authorize(&conn, Lang::Fr).await;
    assert!(signed_in.is_ok(), "{signed_in:?}");
    let Ok(session) = connector.connect(&conn).await else {
        panic!("the fake refuses the connection");
    };
    (fake, session, conn)
}

fn server_call(
    conn: &jarvis_protocol::Connection,
    tool: &str,
    decision: Option<Decision>,
    arguments: Value,
) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: conn.id().owner(),
        tool: tool.to_owned(),
        arguments,
        decision,
        summary: None,
        label: None,
    }
}

#[tokio::test]
async fn docs_session_offers_translated_actions_never_update_doc_and_reads_title() {
    let (_fake, session, conn) = docs_session(MetadataReply::Structured(json!({
        "content": { "title": "Compte rendu", "body": { "content": [] } },
    })))
    .await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, ["read_doc", "append_to_doc", "replace_in_doc"]);
    assert!(!names.contains(&"update_doc"));

    let append = server_call(
        &conn,
        "append_to_doc",
        Some(Decision::Ask),
        json!({ "documentId": "doc-1", "text": "Suite" }),
    );
    assert_eq!(
        session.object_tool(&append).map(|tool| tool.name),
        Some("read_doc")
    );
    assert_eq!(
        session
            .object(&TurnId::new("t1"), &append, CancellationToken::new())
            .await,
        CallObject::Named("Compte rendu".to_owned())
    );
    session.stop().await;
}

#[tokio::test]
async fn translated_append_and_replace_answer_googles_approval_and_send_exact_update_doc() {
    let (fake, session, conn) = docs_session(MetadataReply::Missing).await;

    let append = server_call(
        &conn,
        "append_to_doc",
        Some(Decision::Ask),
        json!({ "documentId": "doc-1", "text": "Nouveau paragraphe." }),
    );
    let outcome = session
        .call(
            &TurnId::new("t1"),
            Lang::Fr,
            &append,
            CancellationToken::new(),
        )
        .await
        .outcome;
    assert_eq!(outcome, ToolOutcome::Done);

    let replace = server_call(
        &conn,
        "replace_in_doc",
        Some(Decision::Ask),
        json!({ "documentId": "doc-1", "find": "Projet", "replace": "Produit" }),
    );
    let outcome = session
        .call(
            &TurnId::new("t1"),
            Lang::Fr,
            &replace,
            CancellationToken::new(),
        )
        .await
        .outcome;
    assert_eq!(outcome, ToolOutcome::Done);

    session.stop().await;
    let behaviour = fake.behaviour.lock();
    assert_eq!(behaviour.ran_names, ["update_doc", "update_doc"]);
    assert_eq!(
        behaviour.ran,
        [
            json!({
                "documentId": "doc-1",
                "requests": [{
                    "insertText": {
                        "text": "Nouveau paragraphe.",
                        "endOfSegmentLocation": { "segmentId": "" },
                    },
                }],
            }),
            json!({
                "documentId": "doc-1",
                "requests": [{
                    "replaceAllText": {
                        "containsText": { "text": "Projet", "matchCase": true },
                        "replaceText": "Produit",
                    },
                }],
            }),
        ]
    );
}

#[tokio::test]
async fn translated_action_without_a_card_runs_nothing_and_direct_update_doc_is_refused() {
    let (fake, session, conn) = docs_session(MetadataReply::Missing).await;

    for decision in [None, Some(Decision::Allow)] {
        let append = server_call(
            &conn,
            "append_to_doc",
            decision,
            json!({ "documentId": "doc-1", "text": "Sans carte" }),
        );
        let result = session
            .call(
                &TurnId::new("t1"),
                Lang::Fr,
                &append,
                CancellationToken::new(),
            )
            .await;
        assert_ne!(result.outcome, ToolOutcome::Done, "{decision:?}");
    }

    let direct = server_call(
        &conn,
        "update_doc",
        Some(Decision::Ask),
        json!({ "documentId": "doc-1", "requests": [] }),
    );
    let result = session
        .call(
            &TurnId::new("t1"),
            Lang::Fr,
            &direct,
            CancellationToken::new(),
        )
        .await;
    assert_ne!(result.outcome, ToolOutcome::Done);

    session.stop().await;
    assert_eq!(fake.behaviour.lock().ran, [] as [Value; 0]);
}

#[tokio::test]
async fn slides_session_names_the_presentation_and_sends_one_update_per_change() {
    let tools = [
        "read_presentation",
        "read_slide_page",
        "read_slide_page_thumbnail",
        "update_presentation",
    ]
    .iter()
    .map(|name| json!({ "name": name, "inputSchema": { "type": "object", "properties": {} } }))
    .collect();
    let (fake, session, conn) = translated_session(
        "slidesmcp.googleapis.com",
        tools,
        "read_presentation",
        MetadataReply::Structured(json!({ "content": { "title": "Bilan" } })),
    )
    .await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "read_presentation",
            "read_slide_page",
            "replace_in_slides",
            "add_slide",
        ]
    );

    let replace = server_call(
        &conn,
        "replace_in_slides",
        Some(Decision::Ask),
        json!({ "presentationId": "p-1", "find": "2025", "replace": "2026" }),
    );
    assert_eq!(
        session.object_tool(&replace).map(|tool| tool.name),
        Some("read_presentation")
    );
    assert_eq!(
        session
            .object(&TurnId::new("t1"), &replace, CancellationToken::new())
            .await,
        CallObject::Named("Bilan".to_owned())
    );
    let add = server_call(
        &conn,
        "add_slide",
        Some(Decision::Ask),
        json!({ "presentationId": "p-1", "title": "Suite", "text": "Un point" }),
    );
    for call in [&replace, &add] {
        let outcome = session
            .call(&TurnId::new("t1"), Lang::Fr, call, CancellationToken::new())
            .await
            .outcome;
        assert_eq!(outcome, ToolOutcome::Done, "{}", call.tool);
    }
    let direct = server_call(
        &conn,
        "update_presentation",
        Some(Decision::Ask),
        json!({ "presentationId": "p-1", "requests": [] }),
    );
    let result = session
        .call(
            &TurnId::new("t1"),
            Lang::Fr,
            &direct,
            CancellationToken::new(),
        )
        .await;
    assert_ne!(result.outcome, ToolOutcome::Done);

    session.stop().await;
    let behaviour = fake.behaviour.lock();
    assert_eq!(
        behaviour.ran_names,
        ["update_presentation", "update_presentation"]
    );
    assert_eq!(
        behaviour.ran[1]["requests"].as_array().map(Vec::len),
        Some(3)
    );
}
