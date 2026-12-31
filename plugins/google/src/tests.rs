//! The plugin's MCP face against fake Google servers on loopback ports
//! (ADR-0121, ADR-0122, ADR-0145, ADR-0146, ADR-0148, ADR-0210, JAR-728):
//! the tools each service offers, the short account tokens in `_meta`,
//! prepared cards, object names and the home line, Google's approval form
//! answered only when the core showed the card, and the translated actions.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed unwrap is a failed test"
)]

use jarvis_protocol::{MCP_META_ACCOUNTS, MCP_META_ASKED, PLUGIN_PREPARE_TOOL};
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, MetaObject};
use serde_json::{Map, Value, json};
use tokio_util::sync::CancellationToken;

use crate::server::GoogleServer;
use crate::test_server::{Behaviour, Fake};

fn meta_of(tokens: &[(&str, &str)], asked: bool) -> MetaObject {
    let mut map = Map::new();
    if !tokens.is_empty() {
        let mut accounts = Map::new();
        for (id, token) in tokens {
            accounts.insert((*id).to_owned(), Value::String((*token).to_owned()));
        }
        map.insert(MCP_META_ACCOUNTS.to_owned(), Value::Object(accounts));
    }
    if asked {
        map.insert(MCP_META_ASKED.to_owned(), Value::Bool(true));
    }
    MetaObject(map)
}

fn request(name: &str, arguments: Value) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(name.to_owned());
    match arguments {
        Value::Object(map) => request.arguments = Some(map),
        Value::Null => {}
        other => panic!("a call's arguments must be an object: {other}"),
    }
    request
}

fn complete(response: CallToolResponse) -> CallToolResult {
    match response {
        CallToolResponse::Complete(result) => result,
        other => panic!("not a completed tool result: {other:?}"),
    }
}

async fn call(
    server: &GoogleServer,
    meta: &MetaObject,
    name: &str,
    arguments: Value,
) -> Result<CallToolResponse, rmcp::model::ErrorData> {
    server
        .handle_call(request(name, arguments), meta, CancellationToken::new())
        .await
}

fn structured(result: &CallToolResult) -> &Value {
    result
        .structured_content
        .as_ref()
        .expect("the answer holds structured content")
}

fn seen_call(fake: &Fake, name: &str) -> Vec<(String, Option<String>)> {
    fake.seen()
        .into_iter()
        .filter(|seen| {
            seen.message["method"] == "tools/call" && seen.message["params"]["name"] == name
        })
        .map(|seen| {
            (
                seen.message["params"]["arguments"].to_string(),
                seen.authorization,
            )
        })
        .collect()
}

#[tokio::test]
async fn lists_the_offered_tools_of_every_service_without_a_token() {
    let fake = Fake::start(Behaviour::default()).await;
    let server = GoogleServer::new(&fake.config()).unwrap();
    let tools = server
        .all_tools(&CancellationToken::new())
        .await
        .expect("Google's tools are listed");
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "list_events",
            "create_event",
            "send_message",
            "search_threads",
            "search_files",
            "list_recent_files",
            "get_file_metadata",
            "read_file_content",
            "create_file",
            "copy_file",
            "update_file",
            "share_file",
            "trash_file",
            "get_spreadsheet",
            "get_values",
            "append_values",
            "update_values",
            "update_formulas",
            "batch_clear_values",
            "read_doc",
            "append_to_doc",
            "replace_in_doc",
            "read_presentation",
            "read_slide_page",
            "replace_in_slides",
            "add_slide",
        ]
    );
    assert!(!names.contains(&"delete_event"));
    assert!(!names.contains(&"reply"));
    assert!(!names.contains(&"update_doc"));
    assert!(!names.contains(&"update_presentation"));
    let listings: Vec<_> = fake
        .seen()
        .into_iter()
        .filter(|seen| seen.message["method"] == "tools/list")
        .collect();
    assert_eq!(listings.len(), 6);
    assert!(listings.iter().all(|seen| seen.authorization.is_none()));
}

#[tokio::test]
async fn prepare_reads_the_object_and_the_home_line_with_the_account_token() {
    let fake = Fake::start(Behaviour::default()).await;
    let server = GoogleServer::new(&fake.config()).unwrap();
    let meta = meta_of(
        &[
            ("google_docs", "doc-token"),
            ("google_calendar", "cal-token"),
        ],
        false,
    );
    let answer = call(
        &server,
        &meta,
        PLUGIN_PREPARE_TOOL,
        json!({
            "phase": "object",
            "tool": "append_to_doc",
            "arguments": { "documentId": "d1", "text": "Suite" },
        }),
    )
    .await
    .expect("a prepared object");
    let answer = complete(answer);
    assert_eq!(answer.is_error, Some(false));
    assert_eq!(structured(&answer), &json!({ "name": "Compte rendu" }));
    assert_eq!(
        seen_call(&fake, "read_doc"),
        [(
            r#"{"documentId":"d1"}"#.to_owned(),
            Some("Bearer doc-token".to_owned())
        )]
    );

    let answer = call(
        &server,
        &meta,
        PLUGIN_PREPARE_TOOL,
        json!({
            "phase": "home",
            "tool": "list_events",
            "arguments": { "orderBy": "startTime" },
            "now": 1_766_660_000_000_u64,
        }),
    )
    .await
    .expect("a prepared home line");
    let answer = complete(answer);
    assert_eq!(answer.is_error, Some(false));
    assert!(
        structured(&answer).to_string().contains("Point projet"),
        "{:?}",
        structured(&answer)
    );
    assert_eq!(
        seen_call(&fake, "list_events"),
        [(
            r#"{"orderBy":"startTime"}"#.to_owned(),
            Some("Bearer cal-token".to_owned())
        )]
    );

    let missing = call(
        &server,
        &meta_of(&[("google_calendar", "cal-token")], false),
        PLUGIN_PREPARE_TOOL,
        json!({
            "phase": "object",
            "tool": "append_to_doc",
            "arguments": { "documentId": "d1", "text": "Suite" },
        }),
    )
    .await
    .expect("an unlinked account is a tool error");
    assert_eq!(complete(missing).is_error, Some(true));
    assert_eq!(fake.ran().len(), 2);
}

#[tokio::test]
async fn answers_googles_approval_only_when_the_core_marked_the_call_asked() {
    let fake = Fake::start(Behaviour {
        asks_approval: true,
        ..Behaviour::default()
    })
    .await;
    let server = GoogleServer::new(&fake.config()).unwrap();
    let tokens = [("gmail", "gmail-token")];
    let arguments = json!({
        "to": ["paul@example.com"],
        "subject": "Hi",
        "body": "Hello",
    });

    let unasked = complete(
        call(
            &server,
            &meta_of(&tokens, false),
            "send_message",
            arguments.clone(),
        )
        .await
        .expect("a tool answer"),
    );
    assert_eq!(unasked.is_error, Some(true));
    assert!(fake.ran().is_empty());

    let asked = complete(
        call(
            &server,
            &meta_of(&tokens, true),
            "send_message",
            arguments.clone(),
        )
        .await
        .expect("a tool answer"),
    );
    assert_eq!(asked.is_error, Some(false));
    assert_eq!(fake.ran(), [("send_message".to_owned(), arguments.clone())]);

    let unshown = complete(
        call(
            &server,
            &meta_of(&tokens, true),
            "send_message",
            json!({ "draftId": "d1" }),
        )
        .await
        .expect("a tool answer"),
    );
    assert_eq!(unshown.is_error, Some(true));
    assert_eq!(fake.ran().len(), 1);
}

#[expect(
    clippy::too_many_lines,
    reason = "one case per translated action: Docs then Slides"
)]
#[tokio::test]
async fn translated_actions_send_one_exact_update_and_the_target_stays_hidden() {
    let fake = Fake::start(Behaviour::default()).await;
    let server = GoogleServer::new(&fake.config()).unwrap();
    let meta = meta_of(
        &[
            ("google_docs", "doc-token"),
            ("google_slides", "slides-token"),
            ("gmail", "gmail-token"),
        ],
        false,
    );

    let append = complete(
        call(
            &server,
            &meta,
            "append_to_doc",
            json!({ "documentId": "doc-1", "text": "Suite" }),
        )
        .await
        .expect("a docs action"),
    );
    assert_eq!(append.is_error, Some(false));
    let replace = complete(
        call(
            &server,
            &meta,
            "replace_in_doc",
            json!({ "documentId": "doc-1", "find": "Projet", "replace": "Produit" }),
        )
        .await
        .expect("a docs action"),
    );
    assert_eq!(replace.is_error, Some(false));
    assert!(
        call(
            &server,
            &meta,
            "update_doc",
            json!({ "documentId": "doc-1", "requests": [] }),
        )
        .await
        .is_err()
    );

    let add = complete(
        call(
            &server,
            &meta,
            "add_slide",
            json!({ "presentationId": "p-1", "title": "Suite", "text": "Un point" }),
        )
        .await
        .expect("a slides action"),
    );
    assert_eq!(add.is_error, Some(false));
    let replace = complete(
        call(
            &server,
            &meta,
            "replace_in_slides",
            json!({ "presentationId": "p-1", "find": "2025", "replace": "2026" }),
        )
        .await
        .expect("a slides action"),
    );
    assert_eq!(replace.is_error, Some(false));
    assert!(
        call(
            &server,
            &meta,
            "update_presentation",
            json!({ "presentationId": "p-1", "requests": [] }),
        )
        .await
        .is_err()
    );

    let ran = fake.ran();
    assert_eq!(ran.len(), 4, "{ran:?}");
    assert_eq!(
        ran[0],
        (
            "update_doc".to_owned(),
            json!({
                "documentId": "doc-1",
                "requests": [{
                    "insertText": {
                        "text": "Suite",
                        "endOfSegmentLocation": { "segmentId": "" },
                    },
                }],
            }),
        )
    );
    assert_eq!(
        ran[1],
        (
            "update_doc".to_owned(),
            json!({
                "documentId": "doc-1",
                "requests": [{
                    "replaceAllText": {
                        "containsText": { "text": "Projet", "matchCase": true },
                        "replaceText": "Produit",
                    },
                }],
            }),
        )
    );
    assert_eq!(ran[2].0, "update_presentation");
    let requests = ran[2].1["requests"].as_array().expect("three requests");
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[0]["createSlide"]["slideLayoutReference"]["predefinedLayout"],
        "TITLE_AND_BODY"
    );
    let title_id = requests[0]["createSlide"]["placeholderIdMappings"][0]["objectId"]
        .as_str()
        .expect("a title id");
    let body_id = requests[0]["createSlide"]["placeholderIdMappings"][1]["objectId"]
        .as_str()
        .expect("a body id");
    assert_eq!(
        requests[1],
        json!({ "insertText": { "objectId": title_id, "text": "Suite" } })
    );
    assert_eq!(
        requests[2],
        json!({ "insertText": { "objectId": body_id, "text": "Un point" } })
    );
    assert_eq!(
        ran[3],
        (
            "update_presentation".to_owned(),
            json!({
                "presentationId": "p-1",
                "requests": [{
                    "replaceAllText": {
                        "containsText": { "text": "2025", "matchCase": true },
                        "replaceText": "2026",
                    },
                }],
            }),
        )
    );
}

#[tokio::test]
async fn the_home_line_fails_closed_when_google_asks_errors_or_cancels() {
    let tokens = [("google_calendar", "cal-token")];
    let meta = meta_of(&tokens, false);
    let home = json!({
        "phase": "home",
        "tool": "list_events",
        "arguments": { "orderBy": "startTime" },
        "now": 1_766_660_000_000_u64,
    });

    let asking = Fake::start(Behaviour {
        asks_approval: true,
        ..Behaviour::default()
    })
    .await;
    let server = GoogleServer::new(&asking.config()).unwrap();
    let answer = complete(
        call(&server, &meta, PLUGIN_PREPARE_TOOL, home.clone())
            .await
            .expect("a tool answer"),
    );
    assert_eq!(answer.is_error, Some(true));
    assert!(asking.ran().is_empty());

    let failing = Fake::start(Behaviour {
        call_error: Some("quota exceeded"),
        ..Behaviour::default()
    })
    .await;
    let server = GoogleServer::new(&failing.config()).unwrap();
    let answer = complete(
        call(&server, &meta, PLUGIN_PREPARE_TOOL, home.clone())
            .await
            .expect("a tool answer"),
    );
    assert_eq!(answer.is_error, Some(true));

    let hanging = Fake::start(Behaviour {
        hang: true,
        ..Behaviour::default()
    })
    .await;
    let server = GoogleServer::new(&hanging.config()).unwrap();
    let cancel = CancellationToken::new();
    let soon = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        soon.cancel();
    });
    let answer = server
        .handle_call(request(PLUGIN_PREPARE_TOOL, home), &meta, cancel)
        .await
        .expect("a cancelled call is a tool answer");
    assert_eq!(complete(answer).is_error, Some(true));
}

#[tokio::test]
async fn prepare_card_answers_the_card_the_refusal_and_the_lookup() {
    let fake = Fake::start(Behaviour::default()).await;
    let server = GoogleServer::new(&fake.config()).unwrap();
    let meta = meta_of(&[], false);
    let created = complete(
        call(
            &server,
            &meta,
            PLUGIN_PREPARE_TOOL,
            json!({
                "phase": "card",
                "tool": "create_file",
                "arguments": { "title": "Notes.txt", "textContent": "Bonjour" },
                "lang": "fr",
            }),
        )
        .await
        .expect("a prepared card"),
    );
    assert_eq!(created.is_error, Some(false));
    assert_eq!(
        structured(&created)["card"]["title"],
        "Créer le fichier « Notes.txt »"
    );
    let refused = complete(
        call(
            &server,
            &meta,
            PLUGIN_PREPARE_TOOL,
            json!({
                "phase": "card",
                "tool": "trash_file",
                "arguments": {},
                "object": "Contrat.pdf",
                "lang": "en",
            }),
        )
        .await
        .expect("a prepared refusal"),
    );
    assert_eq!(refused.is_error, Some(false));
    assert_eq!(structured(&refused)["refusal"]["when"], "before_card");
    assert_eq!(
        structured(&refused)["lookup"],
        json!({ "tool": "get_file_metadata", "kind": "file" })
    );
    assert!(fake.ran().is_empty());
}
