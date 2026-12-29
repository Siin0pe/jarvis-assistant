//! The writing server over a fake selection: the tools, their refusals and
//! their cancellation, with no real window and no clipboard.

use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::json;

use jarvis_plugins::test_support::{complete, request, text_of};

use super::{
    CANCELLED, CallToolResult, CancellationToken, ReplaceArgs, Selection, Window, Work,
    WritingError, WritingServer, run,
};
use crate::selection::text::{normalize, selected};

/// The window of the application the user selected text in.
const APP: Window = Window::new(1);

/// Jarvis's window, where a card takes the focus and nothing is selected.
const JARVIS: Window = Window::new(2);

/// A desk of two windows: the application holds the selection, and the
/// fake records the replacements it is given. Only the window that has the
/// focus is read and pasted into, as on a real system.
#[derive(Debug)]
struct FakeSelection {
    text: String,
    focused: Arc<Mutex<Window>>,
    /// Whether the application's window is closed: it cannot get the focus.
    closed: Arc<Mutex<bool>>,
    written: Arc<Mutex<Vec<String>>>,
}

/// What a test sees of the fake once the server owns it.
#[derive(Clone)]
struct Desk {
    focused: Arc<Mutex<Window>>,
    closed: Arc<Mutex<bool>>,
    written: Arc<Mutex<Vec<String>>>,
}

impl Desk {
    /// Jarvis's card opens and takes the focus.
    fn card_opens(&self) {
        *self.focused.lock() = JARVIS;
    }
}

impl FakeSelection {
    fn new(text: &str) -> (Self, Desk) {
        let desk = Desk {
            focused: Arc::new(Mutex::new(APP)),
            closed: Arc::new(Mutex::new(false)),
            written: Arc::new(Mutex::new(Vec::new())),
        };
        (
            Self {
                text: text.to_owned(),
                focused: Arc::clone(&desk.focused),
                closed: Arc::clone(&desk.closed),
                written: Arc::clone(&desk.written),
            },
            desk,
        )
    }
}

impl Selection for FakeSelection {
    fn read(&self, cancel: &CancellationToken) -> Result<String, WritingError> {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        // Jarvis's window has no selection: `Ctrl+C` there copies nothing.
        if *self.focused.lock() == APP {
            Ok(self.text.clone())
        } else {
            Ok(String::new())
        }
    }

    fn replace(
        &self,
        expected: &str,
        text: &str,
        cancel: &CancellationToken,
    ) -> Result<(), WritingError> {
        let current = selected(self, cancel)?;
        // The fake keeps the contract `Selection::replace` states: a selection
        // that changed is refused (the Windows backend checks it in `checked`).
        if normalize(&current) != normalize(expected) {
            return Err(WritingError::SelectionChanged);
        }
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        self.written.lock().push(text.to_owned());
        Ok(())
    }

    fn focused(&self) -> Option<Window> {
        Some(*self.focused.lock())
    }

    fn focus(&self, window: Window, cancel: &CancellationToken) -> Result<(), WritingError> {
        if cancel.is_cancelled() {
            return Err(WritingError::Cancelled);
        }
        if window == APP && *self.closed.lock() {
            return Err(WritingError::FocusLost);
        }
        *self.focused.lock() = window;
        Ok(())
    }
}

/// A server over the selection `text`, with the desk it reads.
fn server(text: &str) -> (WritingServer, Desk) {
    let (selection, desk) = FakeSelection::new(text);
    (WritingServer::new(selection), desk)
}

/// Asks `server` for the selection, as the model does to rewrite it.
async fn read(server: &WritingServer) {
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    assert_eq!(complete(response).is_error, Some(false));
}

/// Asks `server` to replace « Bonjour » with « Salut ».
async fn replace(server: &WritingServer) -> CallToolResult {
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a replacement answers");
    complete(response)
}

#[tokio::test]
async fn a_card_between_the_read_and_the_replacement_gives_the_focus_back() {
    let (server, desk) = server("Bonjour");
    read(&server).await;
    // The replacement is asked on a card, which takes the focus: the
    // paste goes to the application only once it has the focus back.
    desk.card_opens();
    let result = replace(&server).await;
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(*desk.written.lock(), vec!["Salut".to_owned()]);
    assert_eq!(*desk.focused.lock(), APP);
}

#[tokio::test]
async fn a_window_closed_after_the_read_is_a_clear_refusal() {
    let (server, desk) = server("Bonjour");
    read(&server).await;
    desk.card_opens();
    *desk.closed.lock() = true;
    let result = replace(&server).await;
    assert_eq!(result.is_error, Some(true));
    let text = text_of(&result);
    assert!(text.contains("could not get the focus back"), "{text}");
    assert!(!text.contains("Bonjour"), "{text}");
    assert!(desk.written.lock().is_empty());
    // Nothing went to Jarvis's window.
    assert_eq!(*desk.focused.lock(), JARVIS);
}

#[tokio::test]
async fn get_selection_returns_the_selected_text() {
    let (server, _desk) = server("Bonjour");
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "Bonjour");
}

#[tokio::test]
async fn get_selection_reads_line_endings_as_newlines() {
    let (server, _desk) = server("un\r\ndeux\rtrois");
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    assert_eq!(text_of(&complete(response)), "un\ndeux\ntrois");
}

#[tokio::test]
async fn an_empty_selection_is_a_tool_error() {
    let (server, _desk) = server("  ");
    let response = server
        .dispatch(
            request("writing.get_selection", None),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("no text is selected"),
        "{result:?}"
    );
}

#[tokio::test]
async fn replace_selection_rewrites_the_text_it_was_shown() {
    let (server, desk) = server("Bonjour");
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a replacement answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(*desk.written.lock(), vec!["Salut".to_owned()]);
}

#[tokio::test]
async fn replace_selection_compares_line_endings_as_newlines() {
    let (server, desk) = server("un\r\ndeux");
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "un\ndeux", "text": "trois" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("a replacement answers");
    assert_eq!(complete(response).is_error, Some(false));
    assert_eq!(*desk.written.lock(), vec!["trois".to_owned()]);
}

#[tokio::test]
async fn a_selection_that_changed_is_refused_without_its_text() {
    let (server, desk) = server("Autre");
    let response = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    let text = text_of(&result);
    assert!(text.contains("changed"), "{text}");
    // The plugin never puts user content in an error or a log.
    assert!(!text.contains("Autre"), "{text}");
    assert!(!text.contains("Bonjour"), "{text}");
    assert!(!text.contains("Salut"), "{text}");
    assert!(desk.written.lock().is_empty());
}

#[tokio::test]
async fn a_cancelled_call_touches_no_selection() {
    let (server, desk) = server("Bonjour");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let error = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({ "original": "Bonjour", "text": "Salut" })),
            ),
            cancel,
        )
        .await
        .expect_err("the call is cancelled");
    assert!(error.message.contains(CANCELLED), "{error:?}");
    assert!(desk.written.lock().is_empty());
}

#[test]
fn run_refuses_a_cancelled_call_before_touching_the_selection() {
    /// A selection backend that ignores cancellation, so only `run`'s own
    /// guard stops a cancelled call.
    #[derive(Debug, Default)]
    struct UncheckedSelection {
        touched: Mutex<bool>,
    }

    impl Selection for UncheckedSelection {
        fn read(&self, _cancel: &CancellationToken) -> Result<String, WritingError> {
            *self.touched.lock() = true;
            Ok("Bonjour".to_owned())
        }

        fn replace(
            &self,
            _expected: &str,
            _text: &str,
            _cancel: &CancellationToken,
        ) -> Result<(), WritingError> {
            *self.touched.lock() = true;
            Ok(())
        }

        fn focused(&self) -> Option<Window> {
            Some(APP)
        }

        fn focus(&self, _window: Window, _cancel: &CancellationToken) -> Result<(), WritingError> {
            *self.touched.lock() = true;
            Ok(())
        }
    }

    let selection = UncheckedSelection::default();
    let origin = Mutex::new(Some(JARVIS));
    let cancel = CancellationToken::new();
    cancel.cancel();

    for job in [
        Work::Get,
        Work::Replace(ReplaceArgs {
            original: "Bonjour".to_owned(),
            text: "Salut".to_owned(),
        }),
    ] {
        let error =
            run(&selection, &origin, job, &cancel).expect_err("a cancelled call stops at run");
        assert!(matches!(error, WritingError::Cancelled), "{error:?}");
    }
    assert!(!*selection.touched.lock());
}

#[tokio::test]
async fn an_unknown_tool_is_refused() {
    let (server, _desk) = server("Bonjour");
    let error = server
        .dispatch(request("writing.cut", None), CancellationToken::new())
        .await
        .expect_err("an unknown tool is refused");
    assert!(
        error.message.contains("unknown tool writing.cut"),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_unknown_field_is_an_invalid_params_error() {
    let (server, desk) = server("Bonjour");
    let error = server
        .dispatch(
            request(
                "writing.replace_selection",
                Some(json!({
                    "original": "Bonjour",
                    "text": "Salut",
                    "path": "C:\\secret.txt"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("the field is refused");
    assert!(error.message.contains("unknown field"), "{error:?}");
    assert!(desk.written.lock().is_empty());
}

#[cfg(not(windows))]
#[tokio::test]
async fn the_tools_say_writing_is_unavailable_here() {
    let server = WritingServer::system();
    for (tool, arguments) in [
        ("writing.get_selection", None),
        (
            "writing.replace_selection",
            Some(json!({ "original": "a", "text": "b" })),
        ),
    ] {
        let response = server
            .dispatch(request(tool, arguments), CancellationToken::new())
            .await
            .expect("the refusal is a tool result");
        let result = complete(response);
        assert_eq!(result.is_error, Some(true), "{tool}");
        assert!(
            text_of(&result).contains("unavailable on this system"),
            "{tool}: {result:?}"
        );
    }
}

#[test]
fn the_tools_are_the_two_the_manifest_declares() {
    let tools = super::tools::tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        ["writing.get_selection", "writing.replace_selection"]
    );
    assert_eq!(tools[0].input_schema["additionalProperties"], json!(false));
    assert_eq!(tools[1].input_schema["additionalProperties"], json!(false));
    assert_eq!(
        tools[1].input_schema["required"],
        json!(["original", "text"])
    );
}
