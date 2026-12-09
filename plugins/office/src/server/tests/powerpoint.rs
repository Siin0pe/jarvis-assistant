//! `PowerPoint`'s tools, through a fake application.

use serde_json::json;

use super::fakes::{Failure, FakeExcel, FakePowerPoint, FakeWord};
use super::{complete, request, server, text_of};
use crate::server::OfficeServer;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn pptx_read_returns_the_slides() {
    let server = server();
    let response = server
        .dispatch(
            request(
                "pptx.read",
                Some(json!({ "document": "Présentation.pptx" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let text = text_of(&result);
    assert!(text.contains("Slide 1:"), "{text}");
    assert!(text.contains("shape 2: Corps"), "{text}");
    assert!(text.contains("Slide 2: (no text)"), "{text}");
}

#[tokio::test]
async fn pptx_read_can_keep_one_slide() {
    let server = server();
    let response = server
        .dispatch(
            request(
                "pptx.read",
                Some(json!({ "document": "Présentation.pptx", "slide": 2 })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    let text = text_of(&result);
    assert!(text.contains("Slide 2: (no text)"), "{text}");
    assert!(!text.contains("Slide 1"), "{text}");
}

#[tokio::test]
async fn pptx_read_of_a_missing_slide_is_a_tool_error() {
    let server = OfficeServer::new(
        FakeWord::empty(),
        FakePowerPoint::failing(Failure::NoSlide(9)),
        FakeExcel::empty(),
    );
    let response = server
        .dispatch(
            request(
                "pptx.read",
                Some(json!({ "document": "Présentation.pptx", "slide": 9 })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("no slide 9"), "{result:?}");
}

#[tokio::test]
async fn pptx_edit_dispatches_a_replacement_and_an_insertion() {
    let (powerpoint, edited) = FakePowerPoint::new();
    let server = OfficeServer::new(FakeWord::empty(), powerpoint, FakeExcel::empty());
    server
        .dispatch(
            request(
                "pptx.edit",
                Some(json!({
                    "document": "Présentation.pptx",
                    "action": "replace",
                    "slide": 1,
                    "find": "old",
                    "replace": "new"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a replacement answers");
    server
        .dispatch(
            request(
                "pptx.edit",
                Some(json!({
                    "document": "Présentation.pptx",
                    "action": "insert",
                    "slide": 1,
                    "shape": 2,
                    "text": "hello"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("an insertion answers");
    let calls = edited.lock();
    assert!(calls[0].contains("Replace"), "{calls:?}");
    assert!(calls[0].contains("slide: 1"), "{calls:?}");
    assert!(calls[1].contains("Insert"), "{calls:?}");
    assert!(calls[1].contains("shape: 2"), "{calls:?}");
}

#[tokio::test]
async fn pptx_edit_refuses_an_insertion_without_a_shape() {
    let (powerpoint, edited) = FakePowerPoint::new();
    let server = OfficeServer::new(FakeWord::empty(), powerpoint, FakeExcel::empty());
    let response = server
        .dispatch(
            request(
                "pptx.edit",
                Some(json!({
                    "document": "Présentation.pptx",
                    "action": "insert",
                    "slide": 1,
                    "text": "hello"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("shape is required"), "{result:?}");
    assert!(edited.lock().is_empty());
}
