use jarvis_protocol::RequestedToolCall;
use serde_json::json;

use super::*;

fn text(text: &str) -> ToolContent {
    ToolContent::Text {
        text: text.to_owned(),
    }
}

/// A system prompt, one past turn of two messages, then a request that
/// read a result.
fn turn_with(result: &str, after: Vec<ToolContent>) -> Vec<ChatMessage> {
    let mut messages = vec![
        ChatMessage::System("s".to_owned()),
        ChatMessage::User(vec![text("past request")]),
        ChatMessage::Assistant {
            text: "past answer".to_owned(),
            tool_calls: Vec::new(),
        },
        ChatMessage::Context("time".to_owned()),
        ChatMessage::User(vec![text("now")]),
        ChatMessage::Assistant {
            text: String::new(),
            tool_calls: vec![RequestedToolCall {
                id: "m0".into(),
                name: "screen.look".into(),
                arguments: "{}".into(),
            }],
        },
        ChatMessage::Tool {
            call_id: "m0".into(),
            text: result.to_owned(),
        },
    ];
    if !after.is_empty() {
        messages.push(ChatMessage::User(after));
    }
    messages
}

#[test]
fn the_context_budget_is_the_share_the_spec_keeps() {
    // §6.3: 24,000 of 32,768 tokens, scaled to the profile's size.
    assert_eq!(PromptBudget::of_ctx_size(32_768).tokens, 24_000);
    assert_eq!(PromptBudget::of_ctx_size(8_192).tokens, 6_000);
    assert_eq!(PromptBudget::of_ctx_size(0).tokens, 0);
}

#[test]
fn a_link_counts_as_the_line_the_model_reads() {
    let link = ToolContent::ResourceLink {
        uri: "https://a.example/page".to_owned(),
        name: "page".to_owned(),
        title: None,
        description: Some("d".repeat(900)),
        mime_type: None,
    };
    assert_eq!(
        part_tokens(&link),
        estimated_tokens("page <https://a.example/page>")
    );
}

#[test]
fn the_tools_definitions_take_their_part() {
    let tool = ToolSpec {
        name: "abc".to_owned(),
        description: "d".repeat(300),
        input_schema: json!({}),
    };
    let left = PromptBudget::of_ctx_size(8_192).less_tools(&[tool]);
    // 1 for the name, 100 for the description, 1 for the schema.
    assert_eq!(left.tokens, 6_000 - 102);
}

#[test]
fn a_schema_counts_what_its_text_takes() {
    for schema in [
        json!({}),
        json!({ "type": "object", "properties": { "query": { "type": "string" } } }),
        json!({ "items": [1, 2.5, true, null, "é"], "nested": { "a": [{}] } }),
    ] {
        assert_eq!(
            schema_tokens(&schema),
            estimated_tokens(&schema.to_string()),
            "{schema}"
        );
    }
}

#[test]
fn a_screen_capture_does_not_push_the_history_out() {
    // A megabyte of base64 is not a third of a million tokens.
    let image = ToolContent::Image {
        mime_type: "image/png".to_owned(),
        data: "A".repeat(1_000_000),
    };
    let mut messages = turn_with("a capture", vec![image]);
    let sent = messages.clone();
    let mut history = vec![2];
    bound(
        &mut messages,
        &mut history,
        PromptBudget::of_ctx_size(8_192),
    );
    assert_eq!(messages, sent);
    assert_eq!(history, [2]);
}

#[test]
fn the_requests_own_picture_outlives_the_captures_of_its_turn() {
    let image = |data: &str| ToolContent::Image {
        mime_type: "image/png".to_owned(),
        data: data.to_owned(),
    };
    let mut messages = turn_with("a capture", vec![image("old"), image("new")]);
    let request = ChatMessage::User(vec![text("now"), image("given")]);
    messages[4] = request.clone();
    // Room for one capture.
    let budget = PromptBudget::of_ctx_size(8_192);
    bound(&mut messages, &mut vec![2], budget);
    assert!(messages.contains(&request), "{messages:?}");
    assert_eq!(
        messages.last(),
        Some(&ChatMessage::User(vec![text(IMAGE_REMOVED), image("new")]))
    );
}

#[test]
fn the_oldest_history_goes_before_a_result_under_half() {
    // A result under half the budget and a past turn that together pass
    // it: the turn goes whole, and the result stays as it is.
    let result = "a".repeat(8_970);
    let mut messages = turn_with(&result, Vec::new());
    messages[1] = ChatMessage::User(vec![text(&"b".repeat(9_300))]);
    let mut history = vec![2];
    let budget = PromptBudget::of_ctx_size(8_192);
    bound(&mut messages, &mut history, budget);
    assert_eq!(history, Vec::<usize>::new());
    assert_eq!(messages.len(), 5, "{messages:?}");
    let Some(ChatMessage::Tool { text, .. }) = messages.last() else {
        panic!("no result");
    };
    assert_eq!(text, &result);
}

#[test]
fn one_huge_result_leaves_room_for_the_conversation() {
    let mut messages = turn_with(&"a".repeat(100_000), Vec::new());
    let mut history = vec![2];
    bound(
        &mut messages,
        &mut history,
        PromptBudget::of_ctx_size(8_192),
    );
    assert_eq!(history, [2]);
    assert_eq!(messages.len(), 7, "{messages:?}");
    assert!(matches!(&messages[6], ChatMessage::Tool { text, .. }
        if estimated_tokens(text) <= 3_000 && text.ends_with(TRUNCATED)));
}

#[test]
fn a_short_result_is_never_made_longer() {
    // Nothing can fit: the system prompt and the request still go.
    let mut messages = turn_with("ok", Vec::new());
    bound(&mut messages, &mut vec![2], PromptBudget::of_ctx_size(0));
    assert_eq!(messages.len(), 5);
    assert!(matches!(&messages[4], ChatMessage::Tool { text, .. } if text == "ok"));
}

#[test]
fn a_larger_context_keeps_more_of_the_conversation_and_no_more_tools() {
    let at_32k = PromptBudget::of_ctx_size(32_768);
    for (ctx_size, tokens) in [(131_072, 96_000), (262_144, 192_000)] {
        let larger = PromptBudget::of_ctx_size(ctx_size);
        assert_eq!(larger.tokens, tokens);
        assert_eq!(larger.tools_share(), at_32k.tools_share());
    }
    assert_eq!(PromptBudget::of_ctx_size(8_192).tools_share(), 3_000);
}
