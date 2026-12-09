use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_protocol::{MEMORY_ITEM_MAX_BYTES, PluginId, ToolCallId};

use super::*;

fn call(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("t1.1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: MEMORY_REMEMBER.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

#[test]
fn reads_one_bounded_text_and_nothing_else() {
    assert_eq!(
        preference(&json!({ "text": "  je   préfère les réponses courtes " })),
        Ok("je préfère les réponses courtes".to_owned())
    );
    // A preference as long as allowed is kept, spaces collapsed.
    let longest = "a".repeat(PREFERENCE_MAX_CHARS);
    assert_eq!(
        preference(&json!({ "text": longest })).unwrap().len(),
        PREFERENCE_MAX_CHARS
    );

    for arguments in [
        json!({}),
        json!({ "text": 3 }),
        json!({ "text": "x", "kind": "preference" }),
        json!({ "text": "   " }),
        json!({ "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) }),
    ] {
        assert!(preference(&arguments).is_err(), "{arguments}");
    }
}

#[test]
fn a_preference_beyond_the_item_bytes_is_refused() {
    // 300 characters fit their bytes; a four-byte character does not.
    let emoji = "😀".repeat(MEMORY_ITEM_MAX_BYTES / 4 + 1);
    assert!(emoji.chars().count() <= PREFERENCE_MAX_CHARS);
    let reason = preference(&json!({ "text": emoji })).unwrap_err();
    assert!(reason.contains("bytes of UTF-8"), "{reason}");
}

#[test]
fn the_longest_text_is_refused_in_a_readable_way() {
    let reason = preference(&json!({ "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) })).unwrap_err();
    assert!(
        reason.starts_with("memory.remember takes at most 300 characters;"),
        "{reason}"
    );
}

#[test]
fn only_the_cores_tool_is_the_memorys() {
    assert!(is_remember(&call(json!({ "text": "a" }))));
    let mut other = call(json!({ "text": "a" }));
    other.plugin_id = PluginId::new("jarvis.files");
    assert!(!is_remember(&other));
    assert_eq!(check(&other), Ok(()), "another plugin's call is not ours");
}

#[test]
fn the_spec_asks_for_the_one_required_text() {
    let spec = spec();
    assert_eq!(spec.name, MEMORY_REMEMBER);
    assert_eq!(spec.input_schema["required"], json!(["text"]));
    assert_eq!(spec.input_schema["additionalProperties"], false);
    assert!(spec.description.contains("preference"), "{spec:?}");
}

#[derive(Default)]
struct FakeControl {
    remembers: AtomicUsize,
}

#[async_trait]
impl MemoryControl for FakeControl {
    async fn remember(self: Arc<Self>, text: String) -> Result<String, String> {
        self.remembers.fetch_add(1, Ordering::SeqCst);
        Ok(format!("kept {text}"))
    }
}

fn bound() -> (MemoryLink, Arc<FakeControl>) {
    let link = MemoryLink::default();
    let control = Arc::new(FakeControl::default());
    let as_dyn: Arc<dyn MemoryControl> = control.clone();
    link.bind(Arc::downgrade(&as_dyn));
    (link, control)
}

#[tokio::test]
async fn run_reaches_the_answerer_with_the_read_text() {
    let (link, control) = bound();
    assert_eq!(
        run(&link, &call(json!({ "text": "  appelle-moi Armand " }))).await,
        Ok("kept appelle-moi Armand".to_owned())
    );
    assert_eq!(control.remembers.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn run_refuses_an_unreadable_text_before_reaching_the_answerer() {
    let (link, control) = bound();
    let err = run(
        &link,
        &call(json!({ "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) })),
    )
    .await
    .unwrap_err();
    assert!(err.contains("at most 300 characters"), "{err}");
    assert_eq!(control.remembers.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn run_refuses_when_nothing_answers_the_memory() {
    let link = MemoryLink::default();
    assert_eq!(
        run(&link, &call(json!({ "text": "sois bref" }))).await,
        Err("the memory cannot be reached".to_owned())
    );
}

#[tokio::test]
async fn a_link_binds_once() {
    let link = MemoryLink::default();
    assert!(!link.is_bound());
    let first = Arc::new(FakeControl::default());
    let second = Arc::new(FakeControl::default());
    let first_dyn: Arc<dyn MemoryControl> = first.clone();
    link.bind(Arc::downgrade(&first_dyn));
    let second_dyn: Arc<dyn MemoryControl> = second.clone();
    link.bind(Arc::downgrade(&second_dyn));
    assert!(link.is_bound());
    run(&link, &call(json!({ "text": "sois bref" })))
        .await
        .unwrap();
    assert_eq!(first.remembers.load(Ordering::SeqCst), 1);
    assert_eq!(second.remembers.load(Ordering::SeqCst), 0);
}
