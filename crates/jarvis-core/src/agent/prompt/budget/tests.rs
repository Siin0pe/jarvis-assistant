use jarvis_protocol::RequestedToolCall;
use serde_json::json;

use super::{
    ChatMessage, IMAGE_REMOVED, IMAGES_MAX, PROMPT_TOKENS, PromptBudget, TRUNCATED, ToolContent,
    ToolSpec, bound, estimated_tokens, message_tokens, part_tokens, schema_tokens,
};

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

#[test]
fn of_several_long_results_the_one_just_read_stays_whole() {
    // Three parts of a file, each under half the budget (6,000 tokens at
    // 8,192), a little longer each time, after a short result.
    let result = |name: &str, length: usize| ChatMessage::Tool {
        call_id: name.into(),
        text: name.repeat(length),
    };
    let mut messages = turn_with("short", Vec::new());
    messages.extend([result("a", 7_000), result("b", 7_100), result("c", 7_200)]);
    let budget = PromptBudget::of_ctx_size(8_192);
    bound(&mut messages, &mut vec![2], budget);
    let texts: Vec<&str> = messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts[0], "short");
    assert!(texts[1].ends_with(TRUNCATED), "the oldest part is cut");
    assert_eq!(texts[2], "b".repeat(7_100));
    assert_eq!(texts[3], "c".repeat(7_200));
    let total: usize = messages.iter().map(message_tokens).sum();
    assert!(total <= budget.tokens, "{total}");
}

/// Every image a request may be about is still there at the answer, even
/// when the tools' definitions take all their half; one more is not.
#[test]
fn the_images_of_a_request_all_stay_until_the_answer() {
    let image = || ToolContent::Image {
        mime_type: "image/jpeg".to_owned(),
        data: "A".repeat(1_000_000),
    };
    let budget = PromptBudget {
        tokens: PROMPT_TOKENS / 2,
    };
    let left = |count: usize| {
        let mut messages = turn_with("looked", (0..count).map(|_| image()).collect());
        bound(&mut messages, &mut vec![2], budget);
        let Some(ChatMessage::User(parts)) = messages.last() else {
            panic!("the images are gone");
        };
        parts.iter().filter(|part| **part == image()).count()
    };
    assert_eq!(IMAGES_MAX, 4);
    assert_eq!(left(IMAGES_MAX), IMAGES_MAX);
    assert_eq!(left(IMAGES_MAX + 1), IMAGES_MAX);
}

/// The question is about them: the captures the model took since leave first,
/// the newest one excepted.
#[test]
fn the_images_attached_to_the_request_outlast_those_of_the_tools() {
    let image = |data: &str| ToolContent::Image {
        mime_type: "image/png".to_owned(),
        data: data.to_owned(),
    };
    let images = |message: &ChatMessage| -> Vec<String> {
        let ChatMessage::User(parts) = message else {
            return Vec::new();
        };
        let data = parts.iter().filter_map(|part| match part {
            ToolContent::Image { data, .. } => Some(data.clone()),
            _ => None,
        });
        data.collect()
    };
    for (attached, taken, kept) in [
        (vec!["a"], vec!["0", "1", "2", "3"], vec!["1", "2", "3"]),
        (vec!["a", "b", "c", "d"], vec!["0", "1"], vec!["1"]),
        (
            Vec::new(),
            vec!["0", "1", "2", "3", "4"],
            vec!["1", "2", "3", "4"],
        ),
    ] {
        let of = |names: &[&str]| ChatMessage::User(names.iter().map(|name| image(name)).collect());
        let mut messages = vec![
            ChatMessage::System("s".to_owned()),
            ChatMessage::Context("time".to_owned()),
            of(&attached),
            of(&taken),
        ];
        let budget = PromptBudget {
            tokens: PROMPT_TOKENS / 2,
        };
        bound(&mut messages, &mut Vec::new(), budget);
        assert_eq!(images(&messages[2]), attached);
        assert_eq!(images(&messages[3]), kept);
    }
}
