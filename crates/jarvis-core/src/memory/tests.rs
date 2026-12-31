//! Unit tests of the memory service: what a close keeps, a preference the
//! model remembers, and the order between a write and `memory.clear`.

use std::sync::Arc;

use jarvis_protocol::mock::MockMemoryStore;
use jarvis_protocol::{
    CORE_PLUGIN, Decision, Lang, MEMORY_ITEM_MAX_BYTES, MemoryId, MemoryPage, MemoryRewrite,
    PluginId, ToolCall, ToolCallId, TurnId,
};
use parking_lot::Condvar;
use tokio::sync::Notify;

use super::{
    AtomicBool, CommandOutcome, Memory, MemoryCursor, MemoryItem, MemoryKind, MemoryStore, Mutex,
    Ordering, PageSize, SessionId, StoreError, Turn, TurnStatus, UserInput, requests,
};

fn turn(id: &str, input: UserInput, status: TurnStatus, ended_at_ms: u64) -> Arc<Turn> {
    Arc::new(Turn {
        id: TurnId::new(id),
        session_id: SessionId::new("s1"),
        input,
        lang: Lang::Fr,
        output: String::new(),
        status,
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        latency: None,
        started_at_ms: jarvis_protocol::Timestamp::new(0),
        ended_at_ms: Some(jarvis_protocol::Timestamp::new(ended_at_ms)),
    })
}

fn text(text: &str) -> UserInput {
    UserInput::Text {
        attachments: None,
        text: text.into(),
    }
}

#[test]
fn keeps_each_request_answered_to_its_end_once() {
    let long = "é".repeat(MEMORY_ITEM_MAX_BYTES / 2 + 1);
    let fits = "é".repeat(MEMORY_ITEM_MAX_BYTES / 2);
    let done = |id, input| turn(id, input, TurnStatus::Done, 10);
    let turns = [
        turn("t1", text("  mets   du jazz "), TurnStatus::Done, 1),
        done("t2", text("mets du jazz")),
        turn("t3", text("éteins tout"), TurnStatus::Interrupted, 3),
        turn("t4", text("envoie le mail"), TurnStatus::Failed, 4),
        done(
            "t5",
            UserInput::Notice {
                plugin_id: None,
                text: "rappel".into(),
            },
        ),
        done("t6", text("   ")),
        done("t7", text(&long)),
        done("t8", text("oui")),
        done("t9", text("Au revoir.")),
        turn("t10", text(&fits), TurnStatus::Done, 7),
        done("t11", text("Jarvis.")),
    ];
    let items = requests(&SessionId::new("s1"), &turns);
    let kept: Vec<(&str, u64)> = items
        .iter()
        .map(|item| (item.content.as_str(), item.created_at_ms.get()))
        .collect();
    assert_eq!(kept, [("mets du jazz", 1), (fits.as_str(), 7)]);
    assert!(items.iter().all(|item| item.kind == MemoryKind::Request
        && item.source_session == Some(SessionId::new("s1"))));
    assert_ne!(items[0].id, items[1].id);
}

/// Kept as a request, the sentence that taught a procedure would be recalled
/// and followed after the procedure was refused, corrected or forgotten.
#[test]
fn keeps_no_request_from_a_turn_that_taught_a_procedure() {
    let asked = |id: &str, said: &str, arguments: serde_json::Value| {
        let mut turn = Arc::unwrap_or_clone(turn(id, text(said), TurnStatus::Done, 1));
        turn.tool_calls.push(ToolCall {
            id: ToolCallId::new(id),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: "memory.remember".to_owned(),
            arguments,
            decision: Some(Decision::Deny),
            summary: None,
            label: None,
        });
        Arc::new(turn)
    };
    let turns = [
        asked(
            "t1",
            "pour mes fiches, fais un plan",
            serde_json::json!({ "task": "fiche", "text": "Fais un plan." }),
        ),
        asked(
            "t2",
            "retiens que j'aime le thé",
            serde_json::json!({ "text": "L'utilisateur aime le thé." }),
        ),
    ];
    let items = requests(&SessionId::new("s1"), &turns);
    let kept: Vec<&str> = items.iter().map(|item| item.content.as_str()).collect();
    assert_eq!(kept, ["retiens que j'aime le thé"]);
}

/// A `clear` that arrives while a `list` waits for a keep must wait for
/// that keep: clearing the store before the write lands lets the
/// memories come back.
#[tokio::test]
async fn a_clear_waits_for_the_write_a_list_is_awaiting() {
    use std::task::Poll;
    use std::time::Duration;

    use jarvis_protocol::mock::MockMemoryStore;
    use tokio::sync::Notify;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(store.clone()));
    // Hold the keep before its write, as a slow history does.
    let release = Arc::new(Notify::new());
    let held = Arc::clone(&release);
    memory.keep_after(
        async move { held.notified().await },
        &SessionId::new("s1"),
        &[turn("t1", text("mets du jazz"), TurnStatus::Done, 1)],
    );

    // The list takes the keep to be written and waits for it.
    let mut list = std::pin::pin!(memory.list(None, PageSize::MAX));
    let first = std::future::poll_fn(|cx| Poll::Ready(list.as_mut().poll(cx))).await;
    assert!(first.is_pending());

    // A clear, arriving now, must not answer while that write runs.
    let mut clearing = {
        let memory = Arc::clone(&memory);
        tokio::spawn(async move { memory.clear().await })
    };
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut clearing)
            .await
            .is_err(),
        "the clear answered before the write a list was awaiting"
    );

    release.notify_one();
    list.await;
    assert_eq!(clearing.await.unwrap(), CommandOutcome::Accepted);
    assert_eq!(store.items(), []);
}

/// A preference the model remembered is kept under its own kind, dated
/// by the clock, and recalled on the next turn whatever is asked.
#[tokio::test]
async fn a_remembered_preference_is_kept_with_its_kind_and_recalled() {
    use jarvis_protocol::mock::MockMemoryStore;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Memory::new(store.clone());
    assert_eq!(
        memory
            .remember_preference(
                "je préfère les réponses courtes".to_owned(),
                jarvis_protocol::Timestamp::new(7)
            )
            .await,
        Ok(true)
    );
    let kept = store.items();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].kind, MemoryKind::Preference);
    assert_eq!(kept[0].content, "je préfère les réponses courtes");
    assert_eq!(kept[0].created_at_ms, jarvis_protocol::Timestamp::new(7));
    assert_eq!(
        memory.recall().await,
        kept,
        "a preference is recalled whatever is asked"
    );
}

#[tokio::test]
async fn a_remembered_procedure_is_kept_with_its_task_and_recalled_whatever_is_asked() {
    use jarvis_protocol::mock::MockMemoryStore;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Memory::new(store.clone());
    assert_eq!(
        memory
            .remember_procedure(
                "fiche de révision".to_owned(),
                "fais un plan puis ajoute des exemples".to_owned(),
                jarvis_protocol::Timestamp::new(9),
            )
            .await,
        Ok(true)
    );
    let kept = store.items();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].kind, MemoryKind::Procedure);
    assert_eq!(kept[0].task.as_deref(), Some("fiche de révision"));
    assert_eq!(kept[0].content, "fais un plan puis ajoute des exemples");
    assert_eq!(memory.recall().await, kept);
}

#[tokio::test]
async fn recall_keeps_the_newest_preferences_and_procedures_and_drops_the_oldest() {
    use jarvis_protocol::mock::MockMemoryStore;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Memory::new(store);
    for at in 1..=5 {
        assert_eq!(
            memory
                .remember_preference(
                    format!("préférence {at}"),
                    jarvis_protocol::Timestamp::new(at),
                )
                .await,
            Ok(true)
        );
    }
    let contents: Vec<String> = memory
        .recall()
        .await
        .into_iter()
        .map(|item| item.content)
        .collect();
    assert_eq!(
        contents,
        [
            "préférence 5",
            "préférence 4",
            "préférence 3",
            "préférence 2"
        ]
    );
}

#[tokio::test]
async fn a_memory_that_is_off_keeps_no_preference() {
    use jarvis_protocol::mock::MockMemoryStore;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Memory::new(store.clone());
    memory.set_enabled(false);
    assert_eq!(
        memory
            .remember_preference("sois bref".to_owned(), jarvis_protocol::Timestamp::new(7))
            .await,
        Ok(false)
    );
    assert_eq!(store.items(), []);
}

#[tokio::test]
async fn a_preference_the_store_refuses_is_an_error() {
    use jarvis_protocol::mock::MockMemoryStore;

    let store = Arc::new(MockMemoryStore::new());
    store.fail(true);
    let memory = Memory::new(store);
    assert!(
        memory
            .remember_preference("sois bref".to_owned(), jarvis_protocol::Timestamp::new(7))
            .await
            .is_err()
    );
}

/// A blocking gate for a store call that a test holds on a blocking thread.
#[derive(Default)]
struct Gate {
    open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    fn wait(&self) {
        let mut open = self.open.lock();
        while !*open {
            self.changed.wait(&mut open);
        }
    }

    fn open(&self) {
        *self.open.lock() = true;
        self.changed.notify_all();
    }
}

/// A store that can hold one call, so a test can order a write against the
/// `memory.clear` it races with.
#[derive(Default)]
struct HeldStore {
    inner: MockMemoryStore,
    hold_remember: AtomicBool,
    remember_entered: Notify,
    remember_gate: Gate,
    hold_clear: AtomicBool,
    clear_entered: Notify,
    clear_gate: Gate,
}

impl MemoryStore for HeldStore {
    fn remember(&self, items: &[MemoryItem]) -> Result<(), StoreError> {
        if self.hold_remember.load(Ordering::SeqCst) {
            self.remember_entered.notify_one();
            self.remember_gate.wait();
        }
        self.inner.remember(items)
    }

    fn recall(&self, k: usize) -> Result<Vec<MemoryItem>, StoreError> {
        self.inner.recall(k)
    }

    fn list(
        &self,
        after: Option<&MemoryCursor>,
        limit: PageSize,
    ) -> Result<MemoryPage, StoreError> {
        self.inner.list(after, limit)
    }

    fn item(&self, id: &MemoryId) -> Result<Option<MemoryItem>, StoreError> {
        self.inner.item(id)
    }

    fn update(&self, id: &MemoryId, content: &str) -> Result<MemoryRewrite, StoreError> {
        self.inner.update(id, content)
    }

    fn forget(&self, id: &MemoryId) -> Result<bool, StoreError> {
        self.inner.forget(id)
    }

    fn clear(&self) -> Result<(), StoreError> {
        if self.hold_clear.load(Ordering::SeqCst) {
            self.inner.clear()?;
            self.clear_entered.notify_one();
            self.clear_gate.wait();
            return Ok(());
        }
        self.inner.clear()
    }
}

/// A preference the model asked to keep before the user cleared the memory
/// must not come back once the clear returns: its write may reach the store
/// after the erasure.
#[tokio::test]
async fn a_preference_requested_before_a_clear_does_not_come_back() {
    use std::task::Poll;

    let store = Arc::new(HeldStore::default());
    // The clear erases the store, then holds inside it, as a slow disk does.
    store.hold_clear.store(true, Ordering::SeqCst);
    let memory = Arc::new(Memory::new(store.clone()));

    let clearing = {
        let memory = Arc::clone(&memory);
        tokio::spawn(async move { memory.clear().await })
    };
    store.clear_entered.notified().await;

    // The model's preference is asked while the clear is erasing it.
    let mut remembering = std::pin::pin!(
        memory.remember_preference("sois bref".to_owned(), jarvis_protocol::Timestamp::new(7))
    );
    // Poll once: the write registers under the generation this clear will
    // invalidate, before the sealed store lets it go on.
    let first = std::future::poll_fn(|cx| Poll::Ready(remembering.as_mut().poll(cx))).await;
    assert!(first.is_pending());

    store.clear_gate.open();
    assert_eq!(clearing.await.unwrap(), CommandOutcome::Accepted);
    assert_eq!(remembering.await, Ok(true));
    assert_eq!(
        store.inner.items(),
        [],
        "a preference cleared by the clear came back"
    );
}

/// A keep that registers while a clear runs (a conversation closing on « au
/// revoir », `listen.stop`, the end of Jarvis) must not bring its requests
/// back once the clear returns.
#[tokio::test]
async fn a_keep_registered_during_a_clear_does_not_come_back() {
    let store = Arc::new(HeldStore::default());
    store.hold_clear.store(true, Ordering::SeqCst);
    let memory = Arc::new(Memory::new(store.clone()));

    let clearing = {
        let memory = Arc::clone(&memory);
        tokio::spawn(async move { memory.clear().await })
    };
    store.clear_entered.notified().await;

    // The conversation closes now: its keep registers while the clear runs.
    memory.keep_after(
        async {},
        &SessionId::new("s1"),
        &[turn("t1", text("mets du jazz"), TurnStatus::Done, 1)],
    );

    store.clear_gate.open();
    assert_eq!(clearing.await.unwrap(), CommandOutcome::Accepted);
    memory.flush().await;
    assert_eq!(
        store.inner.items(),
        [],
        "a keep cleared by the clear came back"
    );
}

/// Waits until `store` holds `count` items, for 5 s at most.
async fn wait_for_items(store: &jarvis_protocol::mock::MockMemoryStore, count: usize) {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while store.items().len() < count {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the keep never wrote");
}

/// `flush` takes the keeps recorded, waits for them, then looks
/// again. A keep registered by a conversation closing while `list` waits
/// must be awaited too, or the page misses it.
#[tokio::test]
async fn a_list_waits_for_a_keep_registered_while_it_waits() {
    use std::task::Poll;
    use std::time::Duration;

    use jarvis_protocol::mock::MockMemoryStore;
    use tokio::sync::Notify;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(store.clone()));
    let first = Arc::new(Notify::new());
    let held = Arc::clone(&first);
    memory.keep_after(
        async move { held.notified().await },
        &SessionId::new("s1"),
        &[turn("t1", text("mets du jazz"), TurnStatus::Done, 1)],
    );
    let mut list = std::pin::pin!(memory.list(None, PageSize::MAX));
    let before = std::future::poll_fn(|cx| Poll::Ready(list.as_mut().poll(cx))).await;
    assert!(before.is_pending(), "the list waits for the first keep");

    // A conversation closes while the list waits: its keep is registered
    // after the flush took the first one.
    let second = Arc::new(Notify::new());
    let held = Arc::clone(&second);
    memory.keep_after(
        async move { held.notified().await },
        &SessionId::new("s2"),
        &[turn("t2", text("mets la radio"), TurnStatus::Done, 2)],
    );
    first.notify_one();
    wait_for_items(&store, 1).await;

    // The first write landed; a single round would let the list answer now.
    assert!(
        tokio::time::timeout(Duration::from_millis(100), list.as_mut())
            .await
            .is_err(),
        "the list answered before the keep registered while it waited"
    );

    second.notify_one();
    let CommandOutcome::Memory { items, .. } = list.await else {
        panic!("no memory page");
    };
    let contents: Vec<&str> = items.iter().map(|item| item.content.as_str()).collect();
    assert_eq!(contents, ["mets la radio", "mets du jazz"]);
}

/// `clear` waits for a keep registered while it waits, then wipes
/// what it wrote. One round would answer `accepted` first, and the write
/// would land after the clear.
#[tokio::test]
async fn a_clear_waits_for_a_keep_registered_while_it_waits() {
    use std::task::Poll;
    use std::time::Duration;

    use jarvis_protocol::mock::MockMemoryStore;
    use tokio::sync::Notify;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(store.clone()));
    let first = Arc::new(Notify::new());
    let held = Arc::clone(&first);
    memory.keep_after(
        async move { held.notified().await },
        &SessionId::new("s1"),
        &[turn("t1", text("mets du jazz"), TurnStatus::Done, 1)],
    );
    let clearing = {
        let memory = Arc::clone(&memory);
        tokio::spawn(async move { memory.clear().await })
    };
    tokio::pin!(clearing);
    let before = std::future::poll_fn(|cx| Poll::Ready(clearing.as_mut().poll(cx))).await;
    assert!(before.is_pending(), "the clear waits for the first keep");

    let second = Arc::new(Notify::new());
    let held = Arc::clone(&second);
    memory.keep_after(
        async move { held.notified().await },
        &SessionId::new("s2"),
        &[turn("t2", text("mets la radio"), TurnStatus::Done, 2)],
    );
    first.notify_one();
    wait_for_items(&store, 1).await;

    // The first write landed; a single round would answer now.
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut clearing)
            .await
            .is_err(),
        "the clear answered before the keep registered while it waited"
    );

    second.notify_one();
    assert_eq!(clearing.await.unwrap(), CommandOutcome::Accepted);
    assert_eq!(
        store.items(),
        [],
        "the keep that waited wrote after the clear"
    );
}

/// A correction waits for the keeps asked before it: one writing the old
/// text behind it would bring that text back.
#[tokio::test]
async fn a_correction_waits_for_the_keeps_asked_before_it() {
    use std::task::Poll;

    let store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(store.clone()));
    memory
        .remember_preference("sois bref".to_owned(), jarvis_protocol::Timestamp::new(1))
        .await
        .unwrap();
    let id = store.items()[0].id.clone();
    let release = Arc::new(Notify::new());
    let held = Arc::clone(&release);
    memory.keep_after(
        async move { held.notified().await },
        &SessionId::new("s1"),
        &[turn("t1", text("sois bref"), TurnStatus::Done, 2)],
    );

    let mut update =
        std::pin::pin!(memory.update(id, "sois précis".to_owned(), jarvis_protocol::Lang::Fr));
    let first = std::future::poll_fn(|cx| Poll::Ready(update.as_mut().poll(cx))).await;
    assert!(first.is_pending(), "the correction waits for the keep");

    release.notify_one();
    assert_eq!(update.await, CommandOutcome::Accepted);
    let contents: Vec<String> = store.items().into_iter().map(|item| item.content).collect();
    assert_eq!(contents, ["sois précis"]);
}
