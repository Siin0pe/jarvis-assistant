use parking_lot::Mutex;
use serde_json::{Value, json};

use super::*;

/// A Word that returns fixed documents and records the edits it is given.
#[derive(Debug)]
struct FakeWord {
    documents: Vec<OpenDocument>,
    text: String,
    error: Option<&'static str>,
    edited: Arc<Mutex<Vec<String>>>,
}

impl FakeWord {
    fn new() -> (Self, Arc<Mutex<Vec<String>>>) {
        let edited = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                documents: vec![OpenDocument {
                    name: "Rapport.docx".to_owned(),
                    path: "C:\\Docs\\Rapport.docx".to_owned(),
                }],
                text: "Bonjour".to_owned(),
                error: None,
                edited: Arc::clone(&edited),
            },
            edited,
        )
    }

    fn failing(message: &'static str) -> Self {
        let (mut word, _edited) = Self::new();
        word.error = Some(message);
        word
    }
}

impl Word for FakeWord {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        match self.error {
            Some(message) => Err(OfficeError::Invalid(message.to_owned())),
            None => Ok(self.documents.clone()),
        }
    }

    fn read(&self, _selector: &Selector) -> Result<String, OfficeError> {
        match self.error {
            Some(message) => Err(OfficeError::Invalid(message.to_owned())),
            None => Ok(self.text.clone()),
        }
    }

    fn edit(
        &self,
        selector: &Selector,
        plan: &crate::edit::EditPlan,
        _cancel: &CancellationToken,
    ) -> Result<Vec<String>, OfficeError> {
        if let Some(message) = self.error {
            return Err(OfficeError::Invalid(message.to_owned()));
        }
        self.edited
            .lock()
            .push(format!("{}:{}", selector.describe(), plan.edits.len()));
        Ok(vec!["changed".to_owned()])
    }
}

fn request(name: &'static str, arguments: Option<Value>) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(name);
    request.arguments = arguments.and_then(|value| value.as_object().cloned());
    request
}

fn complete(response: CallToolResponse) -> CallToolResult {
    match response {
        CallToolResponse::Complete(result) => result,
        other => panic!("not a completed tool result: {other:?}"),
    }
}

fn text_of(result: &CallToolResult) -> &str {
    match result.content.first() {
        Some(ContentBlock::Text(text)) => &text.text,
        other => panic!("no text in {other:?}"),
    }
}

#[tokio::test]
async fn office_list_open_lists_the_open_documents() {
    let (word, _edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let response = server
        .dispatch(request("office.list_open", None), CancellationToken::new())
        .await
        .expect("a listing answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert!(text_of(&result).contains("Rapport.docx"));
    assert!(text_of(&result).contains("C:\\Docs\\Rapport.docx"));
}

#[tokio::test]
async fn docx_read_returns_the_document_text() {
    let (word, _edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let response = server
        .dispatch(
            request("docx.read", Some(json!({ "document": "Rapport.docx" }))),
            CancellationToken::new(),
        )
        .await
        .expect("a read answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "Bonjour");
}

#[tokio::test]
async fn docx_edit_dispatches_the_plan() {
    let (word, edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let response = server
        .dispatch(
            request(
                "docx.edit",
                Some(json!({
                    "document": "Rapport.docx",
                    "action": "replace",
                    "find": "old",
                    "replace": "new"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect("an edit answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    assert_eq!(text_of(&result), "changed");
    assert_eq!(
        *edited.lock(),
        vec!["the window \"Rapport.docx\":1".to_owned()]
    );
}

#[tokio::test]
async fn an_unknown_action_never_reaches_word() {
    let (word, edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let error = server
        .dispatch(
            request(
                "docx.edit",
                Some(json!({
                    "document": "Rapport.docx",
                    "action": "delete",
                    "find": "old"
                })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("the action is refused");
    assert!(error.message.contains("unknown variant"), "{error:?}");
    assert!(edited.lock().is_empty());
}

#[tokio::test]
async fn an_unknown_tool_is_refused() {
    let (word, _edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let error = server
        .dispatch(request("docx.delete", None), CancellationToken::new())
        .await
        .expect_err("an unknown tool is refused");
    assert!(
        error.message.contains("unknown tool docx.delete"),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_unknown_field_is_an_invalid_params_error() {
    let (word, _edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let error = server
        .dispatch(
            request(
                "docx.read",
                Some(json!({ "document": "Rapport.docx", "range": 1 })),
            ),
            CancellationToken::new(),
        )
        .await
        .expect_err("the field is refused");
    assert!(error.message.contains("unknown field"), "{error:?}");
}

#[tokio::test]
async fn a_word_refusal_is_a_tool_error() {
    let server = OfficeServer::new(FakeWord::failing("Word is busy"));
    let response = server
        .dispatch(request("office.list_open", None), CancellationToken::new())
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("Word is busy"), "{result:?}");
}

#[tokio::test]
async fn a_cancelled_call_touches_no_document() {
    let (word, edited) = FakeWord::new();
    let server = OfficeServer::new(word);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let error = server
        .dispatch(
            request(
                "docx.edit",
                Some(json!({
                    "document": "Rapport.docx",
                    "action": "insert",
                    "text": "hello"
                })),
            ),
            cancel,
        )
        .await
        .expect_err("the call is cancelled");
    assert!(error.message.contains(CANCELLED), "{error:?}");
    assert!(edited.lock().is_empty());
}

#[cfg(not(windows))]
#[tokio::test]
async fn the_tools_say_word_is_unavailable_here() {
    let server = OfficeServer::new(crate::word::SystemWord);
    let response = server
        .dispatch(request("office.list_open", None), CancellationToken::new())
        .await
        .expect("the refusal is a tool result");
    let result = complete(response);
    assert_eq!(result.is_error, Some(true));
    assert!(
        text_of(&result).contains("unavailable on this system"),
        "{result:?}"
    );
}

#[test]
fn the_tools_are_the_three_the_manifest_declares() {
    let tools = OfficeServer::tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(names, ["office.list_open", "docx.read", "docx.edit"]);
    assert_eq!(tools[2].input_schema["additionalProperties"], json!(false));
    assert_eq!(
        tools[2].input_schema["properties"]["format"]["additionalProperties"],
        json!(false)
    );
    assert_eq!(
        tools[2].input_schema["required"],
        json!(["document", "action"])
    );
}
