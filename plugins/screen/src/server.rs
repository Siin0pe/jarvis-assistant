//! The MCP server the plugin host starts: `screen.list` and `screen.look`.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use tokio_util::sync::CancellationToken;

use crate::capture::Capturer;
use crate::look;
use crate::screens::Screens;

/// The plugin's tools, each name written once, read by the list the model
/// sees and by the dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
enum ScreenTool {
    #[serde(rename = "screen.list")]
    List,
    #[serde(rename = "screen.look")]
    Look,
}

/// The screen plugin's MCP server.
pub(crate) struct Screen {
    /// What lists the screens and takes the screenshot; a fake in tests,
    /// `display-info` and Windows Graphics Capture in the application.
    capturer: Arc<dyn Capturer>,
}

impl Screen {
    /// Builds the server over `capturer`.
    pub(crate) fn new(capturer: impl Capturer + 'static) -> Self {
        Self {
            capturer: Arc::new(capturer),
        }
    }

    /// The tools the model may call.
    fn tools() -> Vec<Tool> {
        vec![
            Tool::new(
                ScreenTool::List.name(),
                "Lists the user's screens: each one's number, name, size and place on the \
                 desk, the primary one, and the one holding the active window. Call it \
                 before screen.look when the user names a screen (« l'écran de gauche », \
                 « mon deuxième écran »).",
                Arc::new(rmcp::object!({
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                })),
            ),
            Tool::new(
                ScreenTool::Look.name(),
                "Looks at a screen and returns its image to the model. You cannot see the \
                 screen otherwise: call it whenever the user talks about what is on the \
                 screen (« à l'écran », « ce que je vois », an error or a window shown). \
                 Give the target: {\"kind\":\"active_window\"} for the screen of the window \
                 in use, {\"kind\":\"screen\",\"number\":N} from screen.list for another \
                 one, or {\"kind\":\"all\"} when the request may be on any of them. When \
                 Jarvis's own window hides that screen, the window behind is captured and \
                 the result says so. Omit x, y, width and height for the whole screen. A \
                 large capture is sent smaller: to read small text, look again at a zone, in \
                 the screen's own pixels.",
                look::schema(),
            ),
        ]
    }

    /// Runs `request`, stopping as soon as `cancel` fires: the capture
    /// itself checks the token and stops waiting for its frame.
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
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let capturer = Arc::clone(&self.capturer);
        let arguments = request.arguments;
        let token = cancel.clone();
        // Listing and capturing call the system and block the current
        // thread (Windows runs a message loop and reads the frame on the
        // capture thread), so the work goes to the blocking pool, never to an
        // async thread. The token goes with it, so a « stop » frees that
        // thread too.
        let work = tokio::task::spawn_blocking(move || match tool {
            ScreenTool::List => list(capturer.as_ref(), arguments.as_ref()),
            ScreenTool::Look => look::look(capturer.as_ref(), arguments.as_ref(), &token),
        });
        tokio::select! {
            () = cancel.cancelled() => Err(cancelled()),
            result = work => {
                let result = result.map_err(|err| {
                    ErrorData::internal_error(format!("the screen task failed: {err}"), None)
                })?;
                Ok(result.into())
            }
        }
    }
}

/// The screens, one line each, numbered as `screen.look` takes them.
fn list(
    capturer: &dyn Capturer,
    arguments: Option<&serde_json::Map<String, serde_json::Value>>,
) -> CallToolResult {
    if arguments.is_some_and(|arguments| !arguments.is_empty()) {
        return CallToolResult::error(vec![ContentBlock::text(
            "screen.list takes no argument".to_owned(),
        )]);
    }
    match capturer.screens() {
        Ok(displays) => {
            CallToolResult::success(vec![ContentBlock::text(Screens::new(displays).describe())])
        }
        Err(err) => CallToolResult::error(vec![ContentBlock::text(err.to_string())]),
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
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use parking_lot::Mutex;

    use super::{
        CallToolRequestParams, CallToolResponse, CallToolResult, CancellationToken, Capturer,
        ContentBlock, Screen, ScreenTool, look,
    };
    use crate::capture::Shot;
    use crate::fake::FakeScreens;
    use crate::frame::CaptureError;
    use crate::screens::Display;
    use serde_json::{Value, json};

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
        fn screens(&self) -> Result<Vec<Display>, CaptureError> {
            FakeScreens::one(2, 2).screens()
        }

        fn capture(
            &self,
            _screen: &Display,
            _cancel: &CancellationToken,
        ) -> Result<Shot, CaptureError> {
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

    fn window() -> Value {
        json!({ "target": { "kind": "active_window" } })
    }

    fn complete(response: CallToolResponse) -> CallToolResult {
        match response {
            CallToolResponse::Complete(result) => result,
            other => panic!("not a completed tool result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn screen_look_dispatches_to_the_capture() {
        let capturer = FakeScreens::one(2, 2);
        let calls = capturer.captures();
        let screen = Screen::new(capturer);
        let response = screen
            .dispatch(
                request(
                    "screen.look",
                    Some(json!({
                        "target": { "kind": "active_window" },
                        "x": 0,
                        "y": 0,
                        "width": 1,
                        "height": 1
                    })),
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
        let capturer = FakeScreens::one(2, 2);
        let calls = capturer.captures();
        let screen = Screen::new(capturer);
        let err = screen
            .dispatch(request("screen.watch", None), CancellationToken::new())
            .await
            .expect_err("an unknown tool is refused");
        assert!(err.message.contains("unknown tool screen.watch"), "{err:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_look_cancelled_before_it_starts_takes_no_capture() {
        let capturer = FakeScreens::one(2, 2);
        let calls = capturer.captures();
        let screen = Screen::new(capturer);
        let cancel = CancellationToken::new();
        cancel.cancel();
        let err = screen
            .dispatch(request("screen.look", Some(window())), cancel)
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
                screen.dispatch(request("screen.look", Some(window())), cancel.clone()),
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

    #[tokio::test]
    async fn screen_list_gives_every_screen_without_capturing_one() {
        let capturer = FakeScreens::desk();
        let calls = capturer.captures();
        let screen = Screen::new(capturer);
        let response = screen
            .dispatch(request("screen.list", None), CancellationToken::new())
            .await
            .expect("a list answers");
        let result = complete(response);
        assert_eq!(result.is_error, Some(false), "{result:?}");
        let Some(ContentBlock::Text(text)) = result.content.first() else {
            panic!("no text in {result:?}");
        };
        assert_eq!(text.text.lines().count(), 3, "{}", text.text);
        assert!(text.text.starts_with("Screen 1: Left"), "{}", text.text);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn screen_list_refuses_an_argument() {
        let screen = Screen::new(FakeScreens::desk());
        let response = screen
            .dispatch(
                request("screen.list", Some(json!({ "screen": 1 }))),
                CancellationToken::new(),
            )
            .await
            .expect("a refusal is a tool result");
        assert_eq!(complete(response).is_error, Some(true));
    }

    #[test]
    fn the_tools_served_are_the_enums() {
        let served: Vec<String> = Screen::tools()
            .iter()
            .map(|tool| tool.name.to_string())
            .collect();
        let named: Vec<String> = ScreenTool::ALL
            .iter()
            .map(|tool| tool.name().to_owned())
            .collect();
        assert_eq!(served, named);
    }

    #[test]
    fn the_look_takes_a_required_target_and_optional_zone_and_no_other_field() {
        let tools = Screen::tools();
        let look = tools
            .iter()
            .find(|tool| tool.name == "screen.look")
            .expect("the look tool");
        assert_eq!(
            look.input_schema["additionalProperties"],
            serde_json::json!(false)
        );
        assert_eq!(
            look.input_schema["properties"]["width"]["minimum"],
            serde_json::json!(1)
        );
        assert_eq!(look.input_schema["required"], serde_json::json!(["target"]));
        assert_eq!(
            look.input_schema["properties"]["target"]["properties"]["kind"]["enum"],
            serde_json::json!(["active_window", "screen", "all"])
        );
        assert_eq!(
            look.input_schema["properties"]["target"]["required"],
            serde_json::json!(["kind"])
        );
    }
}
