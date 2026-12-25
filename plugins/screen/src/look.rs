//! The `screen.look` tool: its arguments, the screens it captures, the zone
//! it cuts, and the MCP result the model reads.

use std::sync::Arc;

use base64::Engine as _;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject};
use serde::Deserialize;
use serde_json::{Map, Value};
use tokio_util::sync::CancellationToken;

use crate::capture::{Capturer, Shot};
use crate::frame::{CaptureError, Rect};
use crate::png;
use crate::screens::{self, Choice, Display, ScreenError, Screens};
use crate::shrink;
use crate::zone::{Zone, ZoneError};

/// The MIME type of the image the tool returns.
const MIME_PNG: &str = "image/png";

/// What a cancelled call tells the model, if it reads the result at all.
pub(crate) const CANCELLED: &str = "the call was cancelled";

/// The tool's arguments: a screen, a zone of it, or neither.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    /// A screen's number from `screen.list`, or `"all"`.
    #[serde(default)]
    screen: Option<ChoiceArgument>,
    /// Left edge of the zone, in pixels.
    x: Option<i64>,
    /// Top edge of the zone, in pixels.
    y: Option<i64>,
    /// Width of the zone, in pixels.
    width: Option<u32>,
    /// Height of the zone, in pixels.
    height: Option<u32>,
}

/// The `screen` argument, read through [`Choice`]'s own rule.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Value")]
struct ChoiceArgument(Choice);

impl TryFrom<Value> for ChoiceArgument {
    type Error = ScreenError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        Choice::try_from(value).map(Self)
    }
}

/// What one look asks for: which screens, and which zone of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Request {
    /// The screens captured.
    pub(crate) choice: Choice,
    /// The zone cut out of the screen.
    pub(crate) zone: Zone,
}

impl Arguments {
    /// The request these arguments make.
    ///
    /// # Errors
    ///
    /// [`ArgumentError::Zone`] when only some of the four values are given,
    /// or when [`Zone::validate`] refuses them, and
    /// [`ArgumentError::ZoneOnAll`] for a zone on every screen.
    fn into_request(self) -> Result<Request, ArgumentError> {
        let choice = self.screen.map_or(Choice::Current, |screen| screen.0);
        let zone = match (self.x, self.y, self.width, self.height) {
            (None, None, None, None) => Zone::Whole,
            (Some(x), Some(y), Some(width), Some(height)) => {
                let zone = Zone::Rect {
                    x,
                    y,
                    width,
                    height,
                };
                zone.validate()?;
                zone
            }
            _other => return Err(ZoneError::Incomplete.into()),
        };
        if choice == Choice::All && zone != Zone::Whole {
            return Err(ArgumentError::ZoneOnAll);
        }
        Ok(Request { choice, zone })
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
    /// A zone asked of every screen at once.
    #[error("a zone is in one screen's pixels: give that screen's number, not \"all\"")]
    ZoneOnAll,
}

/// The JSON schema of the tool's arguments, as `tools/list` returns it.
#[must_use]
pub(crate) fn schema() -> Arc<JsonObject> {
    Arc::new(rmcp::object!({
        "type": "object",
        "properties": {
            "screen": {
                "anyOf": [
                    { "type": "integer", "minimum": 1 },
                    { "type": "string", "enum": [screens::ALL] }
                ],
                "description": "A screen's number from screen.list, or \"all\" for every screen. Omit it for the screen of the active window."
            },
            "x": {
                "type": "integer",
                "minimum": 0,
                "description": "Left edge of the zone, in pixels from the left edge of the whole image: the screen's, or the window's when Jarvis hides the screen."
            },
            "y": {
                "type": "integer",
                "minimum": 0,
                "description": "Top edge of the zone, in pixels from the top edge of the whole image."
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
        "description": "Omit x, y, width and height to look at the whole screen."
    }))
}

/// Why a look gives no image.
enum Failure {
    /// The call was cancelled.
    Cancelled,
    /// A reason the model reads and can act on.
    Refused(String),
}

impl From<CaptureError> for Failure {
    fn from(err: CaptureError) -> Self {
        Self::Refused(err.to_string())
    }
}

impl From<ScreenError> for Failure {
    fn from(err: ScreenError) -> Self {
        Self::Refused(err.to_string())
    }
}

impl From<ZoneError> for Failure {
    fn from(err: ZoneError) -> Self {
        Self::Refused(err.to_string())
    }
}

impl From<ArgumentError> for Failure {
    fn from(err: ArgumentError) -> Self {
        Self::Refused(err.to_string())
    }
}

/// Looks at one screen, a zone of it, or every screen, and returns each as
/// a PNG image brought within its share of the look's visual tokens
/// ([`shrink`]).
///
/// A bad argument, an unknown screen, a zone outside the screen and a
/// failed capture are tool errors: the model reads the reason and can ask
/// again. A cancelled call (`cancel` fired) captures nothing more, and stops
/// before encoding a frame it would have to drop.
#[must_use]
pub(crate) fn look(
    capturer: &dyn Capturer,
    arguments: Option<&Map<String, Value>>,
    cancel: &CancellationToken,
) -> CallToolResult {
    match looked(capturer, arguments, cancel) {
        Ok(content) => CallToolResult::success(content),
        Err(Failure::Cancelled) => tool_error(CANCELLED.to_owned()),
        Err(Failure::Refused(reason)) => tool_error(reason),
    }
}

/// The text and image of each screen [`look`] captures.
fn looked(
    capturer: &dyn Capturer,
    arguments: Option<&Map<String, Value>>,
    cancel: &CancellationToken,
) -> Result<Vec<ContentBlock>, Failure> {
    let stop = || {
        if cancel.is_cancelled() {
            Err(Failure::Cancelled)
        } else {
            Ok(())
        }
    };
    stop()?;
    let request = parse(arguments)?;
    let screens = Screens::new(capturer.screens()?);
    let chosen = screens.chosen(request.choice)?;
    let tokens = shrink::share(chosen.len());
    let mut content = Vec::with_capacity(chosen.len().saturating_mul(2));
    for (number, display) in chosen {
        stop()?;
        let Shot {
            frame,
            behind_jarvis,
        } = capturer.capture(display, cancel)?;
        stop()?;
        let rect = request.zone.rect(frame.width(), frame.height())?;
        let sent = shrink::fit(frame.crop(rect)?, tokens)?;
        stop()?;
        let (sent_width, sent_height) = (sent.width(), sent.height());
        let pixels = png::encode(sent)?;
        content.push(ContentBlock::text(described(
            number,
            display,
            request.zone,
            rect,
            (sent_width, sent_height),
            behind_jarvis.as_deref(),
        )));
        content.push(ContentBlock::image(
            base64::engine::general_purpose::STANDARD.encode(pixels),
            MIME_PNG,
        ));
    }
    Ok(content)
}

/// The line before a screen's image: which screen, what part of it, and the
/// size it is sent at, so the model can ask a zone in the screen's pixels.
/// `behind_jarvis` names the application shown in the screen's place.
fn described(
    number: usize,
    display: &Display,
    zone: Zone,
    rect: Rect,
    (sent_width, sent_height): (u32, u32),
    behind_jarvis: Option<&str>,
) -> String {
    let name = screens::shown_name(&display.name);
    let (hidden, whole) = behind_jarvis.map_or((String::new(), "screen"), |app| {
        let app = screens::shown_name(app);
        let hidden = format!("Jarvis's own window hides it, so this is the window behind, {app}: ");
        (hidden, "window")
    });
    let part = if zone == Zone::Whole {
        format!("the whole {whole}, {}x{} pixels", rect.width, rect.height)
    } else {
        format!(
            "a {}x{} pixel zone at ({}, {})",
            rect.width, rect.height, rect.x, rect.y
        )
    };
    let sent = if (sent_width, sent_height) == (rect.width, rect.height) {
        String::new()
    } else {
        format!(", sent at {sent_width}x{sent_height}")
    };
    format!("Screen {number} ({name}): {hidden}{part}{sent}.")
}

/// Reads the tool's arguments into a request.
///
/// # Errors
///
/// [`ArgumentError`] when the JSON has another shape, an unknown field or
/// values that do not make a request.
pub(crate) fn parse(arguments: Option<&Map<String, Value>>) -> Result<Request, ArgumentError> {
    let arguments: Arguments = if let Some(arguments) = arguments {
        serde_json::from_value(Value::Object(arguments.clone()))?
    } else {
        Arguments::default()
    };
    arguments.into_request()
}

/// A failed look, as the model reads it.
fn tool_error(reason: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(reason)])
}

#[cfg(test)]
mod tests;
