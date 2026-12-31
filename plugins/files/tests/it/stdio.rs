//! The files server as the core starts it: a real child process over stdio.

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    Lang, McpLauncher, McpServerSpec, PluginId, ToolCall, ToolCallId, ToolContent, TurnId,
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
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-files").to_owned(),
        args: Vec::new(),
        env: vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.path().to_string_lossy().into_owned(),
        )],
        accounts: None,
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
        let result = timeout(
            WAIT,
            session.call(&turn, Lang::Fr, one, CancellationToken::new()),
        )
        .await
        .expect("the call took too long");
        let Some(ToolContent::Text { text }) = result.content.first() else {
            panic!("no text in {result:?}");
        };
        assert!(text.contains("hello"), "{text}");
    }
    // An image comes back as one: here a white pixel, as a BMP.
    let photo = dir.path().join("photo.bmp");
    let pixel = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\
        \x01\0\x18\0\0\0\0\0\x04\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xff\xff\xff\0";
    std::fs::write(&photo, pixel).expect("written");
    let look = call("files.read", json!({ "path": photo }));
    let result = timeout(
        WAIT,
        session.call(&turn, Lang::Fr, &look, CancellationToken::new()),
    )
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
    let result = timeout(
        WAIT,
        session.call(&turn, Lang::Fr, &recent, CancellationToken::new()),
    )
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

/// Only a call the gate marked takes a folder with its content.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_filled_folder_goes_to_the_bin_only_with_its_content_approved() {
    let (sender, _notices) = mpsc::channel(8);
    // The journal and the recycle bin are the test's own.
    let data = tempfile::tempdir().expect("a data folder");
    let own = data.path().to_string_lossy().into_owned();
    let server = McpServerSpec {
        name: "files".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-files").to_owned(),
        args: Vec::new(),
        env: vec![
            ("JARVIS_DATA_DIR".to_owned(), own.clone()),
            ("XDG_DATA_HOME".to_owned(), own),
        ],
        accounts: None,
    };
    let plugin = PluginId::new("jarvis.files");
    let session = timeout(WAIT, StdioLauncher.start(&plugin, &server, sender))
        .await
        .expect("the start took too long")
        .expect("the files server starts");
    let dir = tempfile::tempdir().expect("a folder");
    let photos = dir.path().join("photos");
    std::fs::create_dir(&photos).expect("created");
    std::fs::write(photos.join("a.txt"), "kept").expect("written");
    let turn = TurnId::new("t-1");
    for (arguments, gone) in [
        (json!({ "path": photos }), false),
        (json!({ "path": photos, "withContent": false }), false),
        (json!({ "path": photos, "withContent": true }), true),
    ] {
        let call = ToolCall {
            id: ToolCallId::new("call-delete"),
            plugin_id: plugin.clone(),
            tool: "files.delete".to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        };
        let result = timeout(
            WAIT,
            session.call(&turn, Lang::Fr, &call, CancellationToken::new()),
        )
        .await
        .expect("the call took too long");
        assert_eq!(!photos.exists(), gone, "{result:?}");
    }
    let binned = data.path().join("Trash/files/photos/a.txt");
    assert_eq!(std::fs::read_to_string(binned).expect("in the bin"), "kept");
}
