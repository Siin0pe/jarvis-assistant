//! The `screen.look` tool: its arguments, the capture it takes, the zone it
//! cuts, and the MCP result the model reads.

use std::sync::Arc;

use base64::Engine as _;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject};
use serde::Deserialize;
use serde_json::{Map, Value};
use tokio_util::sync::CancellationToken;

use crate::capture::Capturer;
use crate::png;
use crate::zone::{Zone, ZoneError};

/// The MIME type of the image the tool returns.
const MIME_PNG: &str = "image/png";

/// What a cancelled call tells the model, if it reads the result at all.
pub(crate) const CANCELLED: &str = "the call was cancelled";

/// The tool's arguments: a zone, or none of it for the whole screen.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    /// Left edge of the zone, in pixels.
    x: Option<i64>,
    /// Top edge of the zone, in pixels.
    y: Option<i64>,
    /// Width of the zone, in pixels.
    width: Option<u32>,
    /// Height of the zone, in pixels.
    height: Option<u32>,
}

impl Arguments {
    /// The zone these arguments ask for.
    ///
    /// # Errors
    ///
    /// [`ZoneError::Incomplete`] when only some of the four values are
    /// given, and the errors of [`Zone::validate`].
    fn into_zone(self) -> Result<Zone, ZoneError> {
        match (self.x, self.y, self.width, self.height) {
            (None, None, None, None) => Ok(Zone::Whole),
            (Some(x), Some(y), Some(width), Some(height)) => {
                let zone = Zone::Rect {
                    x,
                    y,
                    width,
                    height,
                };
                zone.validate()?;
                Ok(zone)
            }
            _other => Err(ZoneError::Incomplete),
        }
    }
}

/// Why the tool's arguments cannot be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ArgumentError {
    /// The JSON does not have the tool's shape, or has an unknown field.
    #[error("{0}")]
    Shape(#[from] serde_json::Error),
    /// The four values do not make a zone.
    #[error("{0}")]
    Zone(#[from] ZoneError),
}

/// The JSON schema of the tool's arguments, as `tools/list` returns it.
#[must_use]
pub(crate) fn schema() -> Arc<JsonObject> {
    Arc::new(rmcp::object!({
        "type": "object",
        "properties": {
            "x": {
                "type": "integer",
                "minimum": 0,
                "description": "Left edge of the zone, in pixels from the primary screen's left edge."
            },
            "y": {
                "type": "integer",
                "minimum": 0,
                "description": "Top edge of the zone, in pixels from the primary screen's top edge."
            },
            "width": {
                "type": "integer",
                "minimum": 1,
                "description": "Width of the zone, in pixels."
            },
            "height": {
                "type": "integer",
                "minimum": 1,
                "description": "Height of the zone, in pixels."
            }
        },
        "additionalProperties": false,
        "description": "Omit all four to look at the whole primary screen."
    }))
}

/// Looks at a zone of the primary screen and returns it as a PNG image.
///
/// A bad argument, a zone outside the screen and a failed capture are tool
/// errors: the model reads the reason and can ask again. A cancelled call
/// (`cancel` fired) captures nothing, and stops before encoding a frame it
/// would have to drop.
#[must_use]
pub(crate) fn look(
    capturer: &dyn Capturer,
    arguments: Option<&Map<String, Value>>,
    cancel: &CancellationToken,
) -> CallToolResult {
    if cancel.is_cancelled() {
        return cancelled();
    }
    let zone = match parse_zone(arguments) {
        Ok(zone) => zone,
        Err(err) => return tool_error(err.to_string()),
    };
    let frame = match capturer.capture(cancel) {
        Ok(frame) => frame,
        Err(err) => return tool_error(err.to_string()),
    };
    if cancel.is_cancelled() {
        return cancelled();
    }
    let rect = match zone.rect(frame.width(), frame.height()) {
        Ok(rect) => rect,
        Err(err) => return tool_error(err.to_string()),
    };
    let cropped = match frame.crop(rect) {
        Ok(frame) => frame,
        Err(err) => return tool_error(err.to_string()),
    };
    if cancel.is_cancelled() {
        return cancelled();
    }
    let pixels = match png::encode(cropped) {
        Ok(pixels) => pixels,
        Err(err) => return tool_error(err.to_string()),
    };
    let description = if zone == Zone::Whole {
        format!(
            "Captured the whole primary screen, {}x{} pixels.",
            rect.width, rect.height
        )
    } else {
        format!(
            "Captured a {}x{} pixel zone at ({}, {}) of the primary screen.",
            rect.width, rect.height, rect.x, rect.y
        )
    };
    CallToolResult::success(vec![
        ContentBlock::text(description),
        ContentBlock::image(
            base64::engine::general_purpose::STANDARD.encode(pixels),
            MIME_PNG,
        ),
    ])
}

/// Reads the tool's arguments into a zone.
///
/// # Errors
///
/// [`ArgumentError`] when the JSON has another shape, an unknown field or
/// values that do not make a zone.
pub(crate) fn parse_zone(arguments: Option<&Map<String, Value>>) -> Result<Zone, ArgumentError> {
    let arguments: Arguments = if let Some(arguments) = arguments {
        serde_json::from_value(Value::Object(arguments.clone()))?
    } else {
        Arguments::default()
    };
    arguments.into_zone().map_err(ArgumentError::from)
}

/// A failed look, as the model reads it.
fn tool_error(reason: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(reason)])
}

/// A look whose call was cancelled.
fn cancelled() -> CallToolResult {
    tool_error(CANCELLED.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{CaptureError, Frame};

    /// A capturer that returns a frame without touching a screen.
    #[derive(Debug)]
    struct FakeCapturer {
        result: Result<Frame, CaptureError>,
    }

    impl FakeCapturer {
        /// A screen whose pixels follow their position, so a cut can be told
        /// apart from the frame it came from.
        fn screen(width: u32, height: u32) -> Self {
            let mut pixels = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    pixels.extend_from_slice(&[
                        u8::try_from((x * 10) % 256).unwrap(),
                        u8::try_from((y * 10) % 256).unwrap(),
                        u8::try_from((x + y) % 256).unwrap(),
                        255,
                    ]);
                }
            }
            Self {
                result: Frame::new(width, height, pixels),
            }
        }
    }

    impl Capturer for FakeCapturer {
        fn capture(&self, _cancel: &CancellationToken) -> Result<Frame, CaptureError> {
            self.result.clone()
        }
    }

    fn look_at(value: &serde_json::Value, capturer: &FakeCapturer) -> CallToolResult {
        let arguments = value.as_object().expect("an object");
        look(capturer, Some(arguments), &CancellationToken::new())
    }

    fn image_block(result: &CallToolResult) -> &rmcp::model::ImageContent {
        result
            .content
            .iter()
            .find_map(ContentBlock::as_image)
            .expect("an image in the result")
    }

    fn text_of(result: &CallToolResult) -> &str {
        match result.content.first() {
            Some(ContentBlock::Text(text)) => &text.text,
            other => panic!("no text in {other:?}"),
        }
    }

    #[test]
    fn a_look_returns_the_zone_as_a_png_image() {
        let capturer = FakeCapturer::screen(4, 3);
        let result = look_at(
            &serde_json::json!({ "x": 1, "y": 1, "width": 2, "height": 2 }),
            &capturer,
        );
        assert_eq!(result.is_error, Some(false), "{result:?}");
        let block = image_block(&result);
        assert_eq!(block.mime_type, MIME_PNG);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&block.data)
            .expect("valid base64");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let (width, height, pixels) = crate::png::decode(&bytes);
        assert_eq!((width, height), (2, 2));
        assert_eq!(pixels[..4], [10, 10, 2, 255]);
        assert!(text_of(&result).contains("2x2 pixel zone at (1, 1)"));
    }

    #[test]
    fn no_zone_is_the_whole_screen() {
        let capturer = FakeCapturer::screen(4, 3);
        let result = look_at(&serde_json::json!({}), &capturer);
        assert_eq!(result.is_error, Some(false), "{result:?}");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&image_block(&result).data)
            .expect("valid base64");
        let decoded = crate::png::decode(&bytes);
        assert_eq!((decoded.0, decoded.1), (4, 3));
        assert!(text_of(&result).contains("whole primary screen, 4x3 pixels"));
    }

    #[test]
    fn a_zone_outside_the_screen_is_a_tool_error() {
        let capturer = FakeCapturer::screen(10, 10);
        let result = look_at(
            &serde_json::json!({ "x": 9, "y": 0, "width": 2, "height": 1 }),
            &capturer,
        );
        assert_eq!(result.is_error, Some(true));
        assert!(text_of(&result).contains("outside"), "{result:?}");
    }

    #[test]
    fn an_unknown_argument_is_a_tool_error() {
        let capturer = FakeCapturer::screen(10, 10);
        let result = look_at(&serde_json::json!({ "monitor": 2 }), &capturer);
        assert_eq!(result.is_error, Some(true));
        assert!(text_of(&result).contains("unknown field"), "{result:?}");
    }

    #[test]
    fn a_capture_that_fails_is_a_tool_error() {
        let capturer = FakeCapturer {
            result: Err(CaptureError::Capture("the screen is locked".to_owned())),
        };
        let result = look_at(&serde_json::json!({}), &capturer);
        assert_eq!(result.is_error, Some(true));
        assert!(
            text_of(&result).contains("the screen is locked"),
            "{result:?}"
        );
    }

    #[test]
    fn a_cancelled_look_takes_no_capture() {
        let capturer = FakeCapturer {
            result: Err(CaptureError::Capture("the capture must not run".to_owned())),
        };
        let cancel = CancellationToken::new();
        cancel.cancel();
        let result = look(&capturer, None, &cancel);
        assert_eq!(result.is_error, Some(true));
        assert!(text_of(&result).contains(CANCELLED), "{result:?}");
    }
}
