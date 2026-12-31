//! Unit tests of the memory service: a preference or procedure the model
//! remembers, and the order between a write and `memory.clear`.

use std::sync::Arc;

use jarvis_protocol::mock::MockMemoryStore;
use jarvis_protocol::{MemoryId, MemoryPage, MemoryRewrite};
use parking_lot::{Condvar, Mutex};
use tokio::sync::Notify;

use super::{
    AtomicBool, CommandOutcome, Memory, MemoryCursor, MemoryItem, MemoryKind, MemoryStore,
    Ordering, PageSize, StoreError,
};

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
