//! The MCP server the plugin host starts: one tool, `screen.look`.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorData, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use tokio_util::sync::CancellationToken;

use crate::capture::Capturer;
use crate::look;

/// The plugin's tools: one, its name written once, read by the list the
/// model sees and by the dispatch (JAR-312).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name")]
enum ScreenTool {
    #[serde(rename = "screen.look")]
    Look,
}

/// The screen plugin's MCP server.
pub(crate) struct Screen {
    /// What takes the screenshot; a fake in tests, Windows Graphics Capture
    /// in the application.
    capturer: Arc<dyn Capturer>,
}

impl Screen {
    /// Builds the server over `capturer`.
    pub(crate) fn new(capturer: impl Capturer + 'static) -> Self {
        Self {
            capturer: Arc::new(capturer),
        }
    }

    /// The one tool the model may call.
    fn tools() -> Vec<Tool> {
        vec![Tool::new(
            ScreenTool::Look.name(),
            "Looks at a zone of the primary screen and returns its image to the model. \
             Omit x, y, width and height to look at the whole primary screen. You cannot see \
             the screen otherwise: call it whenever the user talks about what is on the \
             screen (« à l'écran », « ce que je vois », an error or a window shown).",
            look::schema(),
        )]
    }

    /// Runs `request`, stopping the look as soon as `cancel` fires: the
    /// capture itself checks the token and stops waiting for its frame.
    async fn dispatch(
        &self,
        request: CallToolRequestParams,
        cancel: CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tool) = ScreenTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name),
                None,
            ));
        };
        match tool {
            ScreenTool::Look => {
                if cancel.is_cancelled() {
                    return Err(cancelled());
                }
                // Capturing blocks the current thread: Windows runs a message
                // loop and the frame is read on the capture thread, so the work
                // goes to the blocking pool, never to an async thread. The
                // token goes with it, so a « stop » frees that thread too.
                let capturer = Arc::clone(&self.capturer);
                let arguments = request.arguments;
                let token = cancel.clone();
                let work = tokio::task::spawn_blocking(move || {
                    look::look(capturer.as_ref(), arguments.as_ref(), &token)
                });
                tokio::select! {
                    () = cancel.cancelled() => Err(cancelled()),
                    result = work => {
                        let result = result.map_err(|err| {
                            ErrorData::internal_error(
                                format!("the capture task failed: {err}"),
                                None,
                            )
                        })?;
                        Ok(result.into())
                    }
                }
            }
        }
    }
}

/// What a cancelled call answers to the client that stopped reading it.
fn cancelled() -> ErrorData {
    ErrorData::internal_error(look::CANCELLED, None)
}

impl ServerHandler for Screen {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(Self::tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.dispatch(request, context.ct).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use parking_lot::Mutex;

    use super::*;
    use crate::frame::{CaptureError, Frame};
    use serde_json::{Value, json};

    /// A capturer that returns a fixed frame and counts its calls.
    #[derive(Debug)]
    struct FakeCapturer {
        calls: Arc<AtomicUsize>,
        result: Result<Frame, CaptureError>,
    }

    impl FakeCapturer {
        fn screen(calls: &Arc<AtomicUsize>, width: u32, height: u32) -> Self {
            let pixels = vec![0_u8; usize::try_from(width * height * 4).expect("a small frame")];
            Self {
                calls: Arc::clone(calls),
                result: Frame::new(width, height, pixels),
            }
        }
    }

    impl Capturer for FakeCapturer {
        fn capture(&self, _cancel: &CancellationToken) -> Result<Frame, CaptureError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.clone()
        }
    }

    /// A capturer that waits until the test releases it, as a locked screen
    /// does until its capture gives up.
    #[derive(Debug)]
    struct BlockingCapturer {
        release: Mutex<Option<Receiver<()>>>,
    }

    impl BlockingCapturer {
        fn new(release: Receiver<()>) -> Self {
            Self {
                release: Mutex::new(Some(release)),
            }
        }
    }

    impl Capturer for BlockingCapturer {
        fn capture(&self, _cancel: &CancellationToken) -> Result<Frame, CaptureError> {
            let release = self.release.lock().take();
            if let Some(release) = release {
                // The test drops the sender once it has seen the cancellation.
                if release.recv().is_err() {
                    // Expected: the blocking capture was released.
                }
            }
            Err(CaptureError::Capture(
                "the blocking capture ended".to_owned(),
            ))
        }
    }

    fn request(name: &'static str, arguments: Option<Value>) -> CallToolRequestParams {
        let mut request = CallToolRequestParams::new(name);
        request.arguments = arguments.and_then(|value| value.as_object().cloned());
        request
    }

    fn complete(response: CallToolResponse) -> rmcp::model::CallToolResult {
        match response {
            CallToolResponse::Complete(result) => result,
            other => panic!("not a completed tool result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn screen_look_dispatches_to_the_capture() {
        let calls = Arc::new(AtomicUsize::new(0));
        let screen = Screen::new(FakeCapturer::screen(&calls, 2, 2));
        let response = screen
            .dispatch(
                request(
                    "screen.look",
                    Some(json!({ "x": 0, "y": 0, "width": 1, "height": 1 })),
                ),
                CancellationToken::new(),
            )
            .await
            .expect("a look answers");
        let result = complete(response);
        assert_eq!(result.is_error, Some(false), "{result:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_unknown_tool_is_refused() {
        let calls = Arc::new(AtomicUsize::new(0));
        let screen = Screen::new(FakeCapturer::screen(&calls, 2, 2));
        let err = screen
            .dispatch(request("screen.watch", None), CancellationToken::new())
            .await
            .expect_err("an unknown tool is refused");
        assert!(err.message.contains("unknown tool screen.watch"), "{err:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_look_cancelled_before_it_starts_takes_no_capture() {
        let calls = Arc::new(AtomicUsize::new(0));
        let screen = Screen::new(FakeCapturer::screen(&calls, 2, 2));
        let cancel = CancellationToken::new();
        cancel.cancel();
        let err = screen
            .dispatch(request("screen.look", None), cancel)
            .await
            .expect_err("a cancelled look is refused");
        assert!(err.message.contains(look::CANCELLED), "{err:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_cancelled_look_returns_before_the_capture_ends() {
        let (release, blocked): (Sender<()>, Receiver<()>) = channel();
        let screen = Screen::new(BlockingCapturer::new(blocked));
        let cancel = CancellationToken::new();
        let canceller = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            cancel.cancel();
        };
        let (result, ()) = tokio::time::timeout(Duration::from_secs(2), async {
            tokio::join!(
                screen.dispatch(request("screen.look", None), cancel.clone()),
                canceller
            )
        })
        .await
        .expect("the cancelled look did not return before its capture");
        let err = result.expect_err("a cancelled look is refused");
        assert!(err.message.contains(look::CANCELLED), "{err:?}");
        // Lets the blocking task end before the runtime drops.
        drop(release);
    }

    #[test]
    fn the_tool_takes_an_optional_zone_and_no_other_field() {
        let tools = Screen::tools();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "screen.look");
        assert_eq!(
            tools[0].input_schema["additionalProperties"],
            serde_json::json!(false)
        );
        assert_eq!(
            tools[0].input_schema["properties"]["width"]["minimum"],
            serde_json::json!(1)
        );
        assert!(tools[0].input_schema.get("required").is_none());
    }
}
