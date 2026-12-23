//! The files server as the core starts it: a real child process over stdio.

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    McpLauncher, McpServerSpec, PluginId, ToolCall, ToolCallId, ToolContent, TurnId,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

#[tokio::test]
async fn a_file_written_through_the_server_is_read_back_and_journaled() {
    let (sender, _notices) = mpsc::channel(8);
    // The plugin's journal goes to a data folder of the test's own.
    let data = tempfile::tempdir().expect("a data folder");
    let server = McpServerSpec {
        name: "files".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-files").to_owned(),
        args: Vec::new(),
        env: vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.path().to_string_lossy().into_owned(),
        )],
    };
    let plugin = PluginId::new("jarvis.files");
    let session = timeout(WAIT, StdioLauncher.start(&plugin, &server, sender))
        .await
        .expect("the start took too long")
        .expect("the files server starts");
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("note.txt").to_string_lossy().into_owned();
    let call = |tool: &str, arguments: Value| ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: plugin.clone(),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    };
    let turn = TurnId::new("t-23");
    let write = call("files.write", json!({ "path": path, "content": "hello" }));
    let read = call("files.read", json!({ "path": path }));
    for one in [&write, &read] {
        let result = timeout(WAIT, session.call(&turn, one, CancellationToken::new()))
            .await
            .expect("the call took too long");
        let Some(ToolContent::Text { text }) = result.content.first() else {
            panic!("no text in {result:?}");
        };
        assert!(text.contains("hello"), "{text}");
    }
    // A long text comes in parts, the first when the call names none.
    let long = dir.path().join("long.txt");
    std::fs::write(&long, "une ligne\n".repeat(2_000)).expect("written");
    for (arguments, heading) in [
        (json!({ "path": long }), "[Part 1 of 2 "),
        (json!({ "path": long, "part": 2 }), "[Part 2 of 2 "),
    ] {
        let one = call("files.read", arguments);
        let result = timeout(WAIT, session.call(&turn, &one, CancellationToken::new()))
            .await
            .expect("the call took too long");
        let Some(ToolContent::Text { text }) = result.content.first() else {
            panic!("no text in {result:?}");
        };
        assert!(text.starts_with(heading), "{}", &text[..60]);
    }
    // An image comes back as one: here a white pixel, as a BMP.
    let photo = dir.path().join("photo.bmp");
    let pixel = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\
        \x01\0\x18\0\0\0\0\0\x04\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xff\xff\xff\0";
    std::fs::write(&photo, pixel).expect("written");
    let look = call("files.read", json!({ "path": photo }));
    let result = timeout(WAIT, session.call(&turn, &look, CancellationToken::new()))
        .await
        .expect("the call took too long");
    let [
        ToolContent::Image {
            mime_type,
            data: shown,
        },
    ] = result.content.as_slice()
    else {
        panic!("no image in {result:?}");
    };
    assert_eq!(mime_type, "image/png");
    assert!(shown.starts_with("iVBORw0KGgo"), "{shown}");
    // The write is in the journal, its path and its kind, never its text.
    let recent = call("files.recent", json!({}));
    let result = timeout(WAIT, session.call(&turn, &recent, CancellationToken::new()))
        .await
        .expect("the call took too long");
    let Some(ToolContent::Text { text }) = result.content.first() else {
        panic!("no text in {result:?}");
    };
    let journal: Value = serde_json::from_str(text).expect("the journal as JSON");
    assert_eq!(journal["changes"][0]["action"], "write", "{text}");
    assert_eq!(journal["changes"][0]["path"], path.as_str(), "{text}");
    assert!(!text.contains("hello"), "{text}");
    let stored = data
        .path()
        .join("plugin-data/jarvis.files/files-journal.json");
    let stored = std::fs::read_to_string(&stored).expect("the journal's file");
    assert!(
        stored.contains("note.txt") && !stored.contains("hello"),
        "{stored}"
    );
}
