//! The look on a fake desk of three screens.

use std::sync::atomic::Ordering;

use super::{
    CANCELLED, CallToolResult, CancellationToken, CaptureError, ContentBlock, MIME_PNG, look,
    shrink,
};
use crate::fake::FakeScreens;
use base64::Engine as _;

fn look_at(value: &serde_json::Value, capturer: &FakeScreens) -> CallToolResult {
    let arguments = value.as_object().expect("an object");
    look(capturer, Some(arguments), &CancellationToken::new())
}

/// Each image of the result, decoded: its size and RGBA pixels.
fn images(result: &CallToolResult) -> Vec<(u32, u32, Vec<u8>)> {
    result
        .content
        .iter()
        .filter_map(ContentBlock::as_image)
        .map(|block| {
            assert_eq!(block.mime_type, MIME_PNG);
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(&block.data)
                .expect("valid base64");
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            crate::png::decode(&bytes)
        })
        .collect()
}

fn texts(result: &CallToolResult) -> Vec<&str> {
    result
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _other => None,
        })
        .collect()
}

fn text_of(result: &CallToolResult) -> &str {
    texts(result)
        .first()
        .copied()
        .expect("a text in the result")
}

#[test]
fn a_look_returns_the_zone_as_a_png_image() {
    let capturer = FakeScreens::one(4, 3);
    let result = look_at(
        &serde_json::json!({
            "target": { "kind": "active_window" },
            "x": 1,
            "y": 1,
            "width": 2,
            "height": 2
        }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let images = images(&result);
    assert_eq!(images.len(), 1);
    let (width, height, pixels) = &images[0];
    assert_eq!((*width, *height), (2, 2));
    assert_eq!(pixels[..4], FakeScreens::pixel(0, 1, 1));
    assert_eq!(
        text_of(&result),
        "Screen 1 (Screen): a 2x2 pixel zone at (1, 1)."
    );
}

#[test]
fn a_screen_jarvis_hides_shows_and_names_the_window_behind() {
    let capturer = FakeScreens::one(4, 3).hidden_by_jarvis("Bro\nwser");
    let text = |arguments| text_of(&look_at(&arguments, &capturer)).to_owned();
    assert_eq!(
        text(serde_json::json!({ "target": { "kind": "active_window" } })),
        "Screen 1 (Screen): Jarvis's own window hides it, so this is the window behind, \
         Browser: the whole window, 4x3 pixels."
    );
    assert_eq!(
        text(serde_json::json!({
            "target": { "kind": "active_window" },
            "x": 1,
            "y": 1,
            "width": 2,
            "height": 2
        })),
        "Screen 1 (Screen): Jarvis's own window hides it, so this is the window behind, \
         Browser: a 2x2 pixel zone at (1, 1)."
    );
}

#[test]
fn the_active_window_target_is_the_whole_screen_of_the_active_window() {
    let capturer = FakeScreens::desk();
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "active_window" } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let images = images(&result);
    assert_eq!(images.len(), 1);
    // The right screen, third numbered and second in the system's list.
    let (width, height, pixels) = &images[0];
    assert_eq!((*width, *height), (40, 30));
    assert_eq!(pixels[..4], FakeScreens::pixel(1, 0, 0));
    assert_eq!(
        text_of(&result),
        "Screen 3 (Right): the whole screen, 40x30 pixels."
    );
    assert_eq!(capturer.captures().load(Ordering::SeqCst), 1);
}

#[test]
fn a_screen_is_chosen_by_its_number() {
    let capturer = FakeScreens::desk();
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "screen", "number": 1 } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let images = images(&result);
    let (width, height, pixels) = &images[0];
    assert_eq!((*width, *height), (48, 64));
    assert_eq!(pixels[..4], FakeScreens::pixel(2, 0, 0));
    assert!(
        text_of(&result).starts_with("Screen 1 (Left)"),
        "{result:?}"
    );
}

#[test]
fn a_zone_is_in_the_chosen_screens_pixels() {
    let capturer = FakeScreens::desk();
    let result = look_at(
        &serde_json::json!({
            "target": { "kind": "screen", "number": 2 },
            "x": 60,
            "y": 40,
            "width": 4,
            "height": 8
        }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let (width, height, pixels) = &images(&result)[0];
    assert_eq!((*width, *height), (4, 8));
    assert_eq!(pixels[..4], FakeScreens::pixel(0, 60, 40));
    // The same zone leaves the smaller right screen.
    let result = look_at(
        &serde_json::json!({
            "target": { "kind": "screen", "number": 3 },
            "x": 60,
            "y": 40,
            "width": 4,
            "height": 8
        }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("outside the 40x30 screen"),
        "{result:?}"
    );
}

#[test]
fn all_captures_every_screen_in_order() {
    let capturer = FakeScreens::desk();
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "all" } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let sizes: Vec<(u32, u32)> = images(&result)
        .iter()
        .map(|(width, height, _pixels)| (*width, *height))
        .collect();
    assert_eq!(sizes, [(48, 64), (64, 48), (40, 30)]);
    assert_eq!(
        texts(&result),
        [
            "Screen 1 (Left): the whole screen, 48x64 pixels.",
            "Screen 2 (Middle): the whole screen, 64x48 pixels.",
            "Screen 3 (Right): the whole screen, 40x30 pixels.",
        ]
    );
    assert_eq!(capturer.captures().load(Ordering::SeqCst), 3);
}

#[test]
fn three_full_hd_screens_together_stay_within_one_looks_tokens() {
    let mut displays = crate::screens::tests::desk();
    for display in &mut displays {
        (display.width, display.height) = (1920, 1080);
    }
    let capturer = FakeScreens::new(displays);
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "all" } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let images = images(&result);
    assert_eq!(images.len(), 3);
    let tokens: u32 = images
        .iter()
        .map(|(width, height, _pixels)| {
            (width / shrink::TOKEN_EDGE) * (height / shrink::TOKEN_EDGE)
        })
        .sum();
    assert!(tokens <= shrink::LOOK_TOKENS, "{tokens} tokens");
    assert!(
        texts(&result)
            .iter()
            .all(|text| text.ends_with("1920x1080 pixels, sent at 864x480.")),
        "{result:?}"
    );
}

#[test]
fn one_full_hd_screen_is_sent_smaller() {
    let capturer = FakeScreens::one(1920, 1080);
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "active_window" } }),
        &capturer,
    );
    let (width, height, _pixels) = &images(&result)[0];
    assert_eq!((*width, *height), (1504, 832));
    assert_eq!(
        text_of(&result),
        "Screen 1 (Screen): the whole screen, 1920x1080 pixels, sent at 1504x832."
    );
}

#[test]
fn a_zone_on_every_screen_is_refused_before_any_capture() {
    let capturer = FakeScreens::desk();
    let result = look_at(
        &serde_json::json!({
            "target": { "kind": "all" },
            "x": 0,
            "y": 0,
            "width": 4,
            "height": 4
        }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("one screen's pixels"),
        "{result:?}"
    );
    assert_eq!(capturer.captures().load(Ordering::SeqCst), 0);
}

#[test]
fn an_unknown_screen_is_a_tool_error() {
    let capturer = FakeScreens::desk();
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "screen", "number": 4 } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("there is no screen 4: 3 screens"),
        "{result:?}"
    );
    for target in [
        serde_json::json!({ "kind": "screen" }),
        serde_json::json!({ "kind": "screen", "number": 0 }),
        serde_json::json!({ "kind": "active_window", "number": 1 }),
        serde_json::json!({ "kind": "all", "number": 1 }),
        serde_json::json!({ "kind": "left" }),
    ] {
        let result = look_at(&serde_json::json!({ "target": target }), &capturer);
        assert_eq!(result.is_error, Some(true), "{result:?}");
    }
    assert_eq!(capturer.captures().load(Ordering::SeqCst), 0);
}

#[test]
fn a_look_without_a_target_is_refused() {
    let capturer = FakeScreens::desk();
    let result = look_at(&serde_json::json!({}), &capturer);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("target"), "{result:?}");
    let result = look(&capturer, None, &CancellationToken::new());
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("target"), "{result:?}");
    assert_eq!(capturer.captures().load(Ordering::SeqCst), 0);
}

#[test]
fn a_zone_outside_the_screen_is_a_tool_error() {
    let capturer = FakeScreens::one(10, 10);
    let result = look_at(
        &serde_json::json!({
            "target": { "kind": "active_window" },
            "x": 9,
            "y": 0,
            "width": 2,
            "height": 1
        }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("outside"), "{result:?}");
}

#[test]
fn an_unknown_argument_is_a_tool_error() {
    let capturer = FakeScreens::one(10, 10);
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "active_window" }, "monitor": 2 }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("unknown field"), "{result:?}");
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "active_window", "screen": 1 } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("unknown field"), "{result:?}");
}

#[test]
fn a_capture_that_fails_is_a_tool_error() {
    let capturer =
        FakeScreens::one(10, 10).failing(CaptureError::Capture("the screen is locked".to_owned()));
    let result = look_at(
        &serde_json::json!({ "target": { "kind": "active_window" } }),
        &capturer,
    );
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("the screen is locked"),
        "{result:?}"
    );
}

#[test]
fn a_cancelled_look_takes_no_capture() {
    let capturer = FakeScreens::desk();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let result = look(&capturer, None, &cancel);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains(CANCELLED), "{result:?}");
    assert_eq!(capturer.captures().load(Ordering::SeqCst), 0);
}
