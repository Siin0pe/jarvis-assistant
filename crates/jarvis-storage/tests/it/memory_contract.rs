//! The long-term memory through the public API: the recall's
//! bound, the atomic batch, the re-remembered item, and the port's errors.

use jarvis_protocol::{
    Lang, MemoryCursor, MemoryId, MemoryItem, MemoryKind, MemoryRewrite, MemoryStore,
    ModelProfileId, PageSize, SessionHead, SessionId, StoreError, Turn, TurnId, TurnStatus,
    UserInput,
};
use jarvis_storage::{Database, MemoryBank, StorageError};

/// Records the session `id` with one turn, as the product does: what a
/// memory item can name as its source.
fn record(db: &mut Database, id: &str) -> Result<(), StorageError> {
    let at = jarvis_protocol::Timestamp::new(1_000);
    let head = SessionHead {
        id: SessionId::new(id),
        profile: ModelProfileId::new("local"),
        created_at_ms: at,
        updated_at_ms: at,
    };
    let turn = Turn {
        id: TurnId::new(format!("{id}-t0")),
        session_id: SessionId::new(id),
        input: UserInput::Text {
            text: "mets du jazz".into(),
        },
        lang: Lang::Fr,
        output: "ok".into(),
        status: TurnStatus::Done,
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        latency: None,
        started_at_ms: at,
        ended_at_ms: Some(at),
    };
    db.save_turn(&head, &turn)
}

fn item(id: &str, kind: MemoryKind, content: &str, source: Option<&str>, at: u64) -> MemoryItem {
    MemoryItem {
        id: MemoryId::new(id),
        kind,
        content: content.into(),
        source_session: source.map(SessionId::new),
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: the size is a constant within range"
)]
fn page(size: u32) -> PageSize {
    PageSize::new(size).unwrap()
}

#[test]
fn recall_with_zero_items_is_empty() {
    let mut db = Database::open_in_memory().unwrap();
    db.remember(&[item("m1", MemoryKind::Request, "joue du jazz", None, 1)])
        .unwrap();
    assert_eq!(db.recall("jazz", 0).unwrap(), []);
}

#[test]
fn preferences_are_recalled_whatever_is_asked_before_the_requests() {
    let mut db = Database::open_in_memory().unwrap();
    db.remember(&[
        item("jazz", MemoryKind::Request, "joue du jazz", None, 9),
        item("rock", MemoryKind::Request, "joue du rock", None, 8),
        item("name", MemoryKind::Preference, "s'appelle Alex", None, 1),
        item(
            "nuts",
            MemoryKind::Preference,
            "allergique aux noix",
            None,
            2,
        ),
        item("likes", MemoryKind::Preference, "aime le jazz", None, 0),
    ])
    .unwrap();
    let recalled = |k| -> Vec<String> {
        let items = db.recall("mets du jazz", k).unwrap();
        items.iter().map(|item| item.id.as_str().into()).collect()
    };
    assert_eq!(
        recalled(9),
        ["likes", "nuts", "name", "jazz", "rock"],
        "the preference that shares a word, the others newest first, then the requests"
    );
    assert_eq!(recalled(2), ["likes", "nuts"], "the bound holds");
}

#[test]
fn a_preference_is_listed_as_a_preference() {
    let mut db = Database::open_in_memory().unwrap();
    db.remember(&[item("m1", MemoryKind::Preference, "aime le café", None, 1)])
        .unwrap();
    let listed = db.list_memory(None, page(10)).unwrap().items;
    assert_eq!(listed[0].kind, MemoryKind::Preference);
}

#[test]
fn a_batch_with_an_impossible_date_is_not_kept_at_all() {
    // One transaction: the good item must not survive the bad one.
    let mut db = Database::open_in_memory().unwrap();
    let batch = [
        item("m1", MemoryKind::Request, "joue du jazz", None, 1),
        item("m2", MemoryKind::Request, "aime le café", None, u64::MAX),
    ];

    assert!(matches!(
        db.remember(&batch),
        Err(StorageError::Timestamp(u64::MAX))
    ));
    assert_eq!(db.list_memory(None, page(10)).unwrap().total, 0);
    assert_eq!(db.recall("jazz", 4).unwrap(), []);
}

#[test]
fn a_renewed_item_takes_the_new_session_and_date() {
    let mut db = Database::open_in_memory().unwrap();
    record(&mut db, "s1").unwrap();
    record(&mut db, "s2").unwrap();
    db.remember(&[item(
        "m1",
        MemoryKind::Request,
        "mets du jazz",
        Some("s1"),
        1,
    )])
    .unwrap();

    db.remember(&[item(
        "m2",
        MemoryKind::Request,
        "mets du jazz",
        Some("s2"),
        5,
    )])
    .unwrap();
    let listed = db.list_memory(None, page(10)).unwrap().items;
    assert_eq!(
        listed,
        [item(
            "m1",
            MemoryKind::Request,
            "mets du jazz",
            Some("s2"),
            5
        )],
        "kept once, under its identifier, with the new date and session"
    );
}

#[test]
fn a_renewed_item_of_a_session_no_longer_kept_loses_its_source() {
    // The documented branch of `remember`: a session that is not in the
    // history is left out of the item, the renewal's path included.
    let mut db = Database::open_in_memory().unwrap();
    record(&mut db, "s1").unwrap();
    db.remember(&[item(
        "m1",
        MemoryKind::Request,
        "mets du jazz",
        Some("s1"),
        1,
    )])
    .unwrap();
    db.delete_session(&SessionId::new("s1")).unwrap();

    db.remember(&[item(
        "m2",
        MemoryKind::Request,
        "mets du jazz",
        Some("s1"),
        5,
    )])
    .unwrap();
    assert_eq!(
        db.list_memory(None, page(10)).unwrap().items,
        [item("m1", MemoryKind::Request, "mets du jazz", None, 5)]
    );
}

#[test]
fn a_cursor_above_i64_is_refused_when_listing_the_memory() {
    let mut db = Database::open_in_memory().unwrap();
    db.remember(&[item("m1", MemoryKind::Request, "x", None, 1)])
        .unwrap();
    let cursor = MemoryCursor {
        created_at_ms: jarvis_protocol::Timestamp::new(u64::MAX),
        id: MemoryId::new("m1"),
    };

    assert!(matches!(
        db.list_memory(Some(&cursor), page(10)),
        Err(StorageError::Timestamp(u64::MAX))
    ));
}

#[test]
fn the_memory_store_opens_the_database_file_it_is_given() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("jarvis.db");
    let store = MemoryBank::open(&path).unwrap();

    assert!(path.is_file(), "the database was not created at {path:?}");
    assert_eq!(store.list(None, page(10)).unwrap().total, 0);
}

#[test]
fn a_refused_remember_is_a_write_error_through_the_port() {
    let store = MemoryBank::new(Database::open_in_memory().unwrap());
    let impossible = item("m1", MemoryKind::Request, "x", None, u64::MAX);

    let Err(StoreError::Write(_)) = store.remember(&[impossible]) else {
        panic!("expected a write error");
    };
}

#[test]
fn a_memory_page_that_holds_every_item_has_no_next() {
    let mut db = Database::open_in_memory().unwrap();
    db.remember(&[
        item("m1", MemoryKind::Request, "a", None, 1),
        item("m2", MemoryKind::Request, "b", None, 2),
    ])
    .unwrap();

    let listed = db.list_memory(None, page(2)).unwrap();
    assert_eq!(listed.items.len(), 2);
    assert_eq!(listed.total, 2);
    assert_eq!(listed.next, None);
}

#[test]
fn recall_of_equally_relevant_items_lists_the_newest_first() {
    let mut db = Database::open_in_memory().unwrap();
    // Same length, same word: FTS5's BM25 rates them alike, so the date
    // decides.
    db.remember(&[
        item("old", MemoryKind::Request, "jazz aa", None, 1),
        item("new", MemoryKind::Request, "jazz bb", None, 5),
    ])
    .unwrap();

    let found = db.recall("jazz", 4).unwrap();
    let ids: Vec<&str> = found.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, ["new", "old"]);
}

#[test]
fn a_corrected_item_keeps_its_place_and_is_found_by_its_new_words_only() {
    let mut db = Database::open_in_memory().unwrap();
    record(&mut db, "s1").unwrap();
    db.remember(&[item(
        "m1",
        MemoryKind::Request,
        "mets du jazz",
        Some("s1"),
        5,
    )])
    .unwrap();

    let rewrite = db.update_memory(&MemoryId::new("m1"), "mets du rock");

    assert_eq!(rewrite.unwrap(), MemoryRewrite::Done);
    let corrected = item("m1", MemoryKind::Request, "mets du rock", Some("s1"), 5);
    assert_eq!(db.recall("jazz", 4).unwrap(), []);
    assert_eq!(
        db.recall("rock", 4).unwrap(),
        std::slice::from_ref(&corrected)
    );
    assert_eq!(
        db.memory_item(&MemoryId::new("m1")).unwrap(),
        Some(corrected)
    );
}

#[test]
fn a_correction_to_another_items_text_or_of_no_item_changes_nothing() {
    let mut db = Database::open_in_memory().unwrap();
    let kept = [
        item("m1", MemoryKind::Request, "mets du jazz", None, 2),
        item("m2", MemoryKind::Request, "mets du rock", None, 1),
    ];
    db.remember(&kept).unwrap();

    let duplicate = db.update_memory(&MemoryId::new("m1"), "mets du rock");
    let unknown = db.update_memory(&MemoryId::new("gone"), "mets du rock");
    let same = db.update_memory(&MemoryId::new("m1"), "mets du jazz");

    assert_eq!(duplicate.unwrap(), MemoryRewrite::Duplicate);
    assert_eq!(unknown.unwrap(), MemoryRewrite::Unknown);
    assert_eq!(same.unwrap(), MemoryRewrite::Done);
    assert_eq!(db.list_memory(None, page(10)).unwrap().items, kept);
    assert_eq!(db.recall("jazz", 4).unwrap(), &kept[..1]);
}
