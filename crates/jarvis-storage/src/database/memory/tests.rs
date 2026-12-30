use super::{Database, MemoryId, MemoryItem, MemoryKind, PageSize, SessionId};
use crate::error::StorageError;

fn with_session() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.conn
        .execute(
            "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms) VALUES ('s1', 'local', '', 0, 0)",
            [],
        )
        .unwrap();
    db
}

fn item(id: &str, content: &str, at: u64) -> MemoryItem {
    MemoryItem {
        id: MemoryId::new(id),
        kind: MemoryKind::Request,
        content: content.into(),
        task: None,
        source_session: Some(SessionId::new("s1")),
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    }
}

fn search_entries(db: &Database) -> i64 {
    db.conn
        .query_row("SELECT COUNT(*) FROM memory_search", [], |row| row.get(0))
        .unwrap()
}

fn page(size: u32) -> PageSize {
    PageSize::new(size).unwrap()
}

#[test]
fn a_request_remembered_as_a_preference_takes_its_kind_and_keeps_it() {
    let mut db = with_session();
    db.remember(&[item("m1", "appelle-moi Alex", 1)]).unwrap();
    let preference = MemoryItem {
        kind: MemoryKind::Preference,
        ..item("m2", "appelle-moi Alex", 2)
    };
    db.remember(std::slice::from_ref(&preference)).unwrap();
    // The same words said again, then kept at a close.
    db.remember(&[item("m3", "appelle-moi Alex", 3)]).unwrap();
    let all = db.list_memory(None, page(10)).unwrap();
    assert_eq!(
        all.items,
        [MemoryItem {
            kind: MemoryKind::Preference,
            ..item("m1", "appelle-moi Alex", 3)
        }]
    );
}

#[test]
fn memory_remember_forget_clear() {
    let mut db = with_session();
    db.remember(&[item("m1", "aime le café", 1), item("m2", "joue du jazz", 2)])
        .unwrap();
    let all = db.list_memory(None, page(10)).unwrap();
    assert_eq!(
        all.items,
        [item("m2", "joue du jazz", 2), item("m1", "aime le café", 1)]
    );
    assert_eq!((all.total, all.next), (2, None));
    assert!(db.forget(&MemoryId::new("m1")).unwrap());
    assert!(!db.forget(&MemoryId::new("m1")).unwrap());
    assert_eq!(db.recall("café", 4).unwrap(), []);
    assert_eq!(search_entries(&db), 1);
    db.clear_memory().unwrap();
    assert_eq!(db.list_memory(None, page(10)).unwrap().total, 0);
    assert_eq!(db.recall("jazz", 4).unwrap(), []);
    assert_eq!(search_entries(&db), 0);
}

#[test]
fn a_request_remembered_again_is_kept_once_with_its_new_date() {
    let mut db = with_session();
    db.remember(&[item("m1", "mets du jazz", 1)]).unwrap();
    db.remember(&[item("m2", "mets du jazz", 5)]).unwrap();
    let all = db.list_memory(None, page(10)).unwrap();
    assert_eq!(all.items, [item("m1", "mets du jazz", 5)]);
    // The search index follows: one entry, found once.
    assert_eq!(
        db.recall("jazz", 4).unwrap(),
        [item("m1", "mets du jazz", 5)]
    );
}

#[test]
fn an_item_of_a_session_not_in_the_history_keeps_no_session() {
    let mut db = Database::open_in_memory().unwrap();
    db.remember(&[item("m1", "mets du jazz", 1)]).unwrap();
    let kept = db.list_memory(None, page(1)).unwrap().items;
    assert_eq!(kept[0].source_session, None);
}

#[test]
fn recall_ranks_by_shared_words_ignoring_case_and_accents() {
    let mut db = with_session();
    db.remember(&[
        item("m1", "Rappelle-moi d'appeler Léa", 1),
        item("m2", "Quelle météo demain à Paris", 2),
        item("m3", "Quelle météo demain à Lyon", 3),
        item("m4", "Joue du jazz", 4),
    ])
    .unwrap();
    let found = db.recall("meteo LYON", 4).unwrap();
    let ids: Vec<&str> = found.iter().map(|item| item.id.as_str()).collect();
    // m3 shares both words, m2 one: m3 first; m1 and m4 none.
    assert_eq!(ids, ["m3", "m2"]);
    assert_eq!(db.recall("meteo lyon", 1).unwrap().len(), 1);
    assert_eq!(db.recall("lea", 4).unwrap()[0].id.as_str(), "m1");
}

/// A request woken by name carries it: the name matches no past request,
/// and takes neither a preference nor a procedure that names Jarvis away.
#[test]
fn recall_searches_past_requests_without_jarvis_s_name() {
    let mut db = with_session();
    let preference = MemoryItem {
        kind: MemoryKind::Preference,
        ..item("m1", "appelle-moi Alex", 1)
    };
    let procedure = MemoryItem {
        kind: MemoryKind::Procedure,
        task: Some("saluer Jarvis".to_owned()),
        ..item("m2", "dis bonjour", 2)
    };
    db.remember(&[
        preference.clone(),
        procedure.clone(),
        item("m3", "Jarvis, envoie un mail", 3),
        item("m4", "J'ai rangé la cave", 4),
    ])
    .unwrap();
    assert_eq!(
        db.recall("Jarvis, mets du jazz", 4).unwrap(),
        std::slice::from_ref(&preference)
    );
    assert_eq!(
        db.recall("J'arvis, mets du jazz", 4).unwrap(),
        std::slice::from_ref(&preference)
    );
    assert_eq!(
        db.recall("Jarvis.", 4).unwrap(),
        std::slice::from_ref(&preference)
    );
    assert_eq!(
        db.recall("Jarvis, saluer Jarvis", 4).unwrap(),
        [procedure, preference]
    );
}

#[test]
fn recall_reads_no_syntax_from_the_query() {
    let mut db = with_session();
    db.remember(&[item("m1", "joue du jazz", 1)]).unwrap();
    for query in [
        "jazz\" OR \"x",
        "jazz*",
        "content:jazz",
        "NEAR(jazz)",
        "-jazz",
    ] {
        assert_eq!(db.recall(query, 4).unwrap().len(), 1, "{query}");
    }
    assert_eq!(db.recall(" ?! ", 4).unwrap(), []);
    assert_eq!(db.recall("AND", 4).unwrap(), []);
}

#[test]
fn list_pages_newest_first_without_skipping_a_shared_millisecond() {
    let mut db = with_session();
    db.remember(&[
        item("a", "un", 1),
        item("b", "deux", 2),
        item("c", "trois", 2),
        item("d", "quatre", 3),
    ])
    .unwrap();
    let first = db.list_memory(None, page(2)).unwrap();
    let ids: Vec<&str> = first.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!((ids, first.total), (vec!["d", "b"], 4));
    let second = db.list_memory(first.next.as_ref(), page(2)).unwrap();
    let ids: Vec<&str> = second.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!((ids, second.next), (vec!["c", "a"], None));
}

/// A row whose kind is stored as literal text reads back with that kind:
/// the stored values never change.
#[test]
fn a_row_written_with_the_literal_kind_text_is_read_back() {
    let db = Database::open_in_memory().unwrap();
    db.conn
        .execute(
            "INSERT INTO memory_items (id, kind, content, task, created_at_ms) VALUES
                 ('m1', 'preference', 'likes tea', NULL, 2),
                 ('m2', 'request', 'call Ana', NULL, 1),
                 ('m3', 'procedure', 'plan then examples', 'revision sheet', 3)",
            [],
        )
        .unwrap();
    let kinds: Vec<_> = db
        .list_memory(None, page(10))
        .unwrap()
        .items
        .into_iter()
        .map(|item| (item.id.as_str().to_owned(), item.kind, item.task))
        .collect();
    assert_eq!(
        kinds,
        [
            (
                "m3".to_owned(),
                MemoryKind::Procedure,
                Some("revision sheet".to_owned())
            ),
            ("m1".to_owned(), MemoryKind::Preference, None),
            ("m2".to_owned(), MemoryKind::Request, None),
        ]
    );
}

#[test]
fn memory_kinds_are_stored_as_their_wire_text() {
    let mut db = with_session();
    let preference = MemoryItem {
        kind: MemoryKind::Preference,
        ..item("m2", "likes tea", 2)
    };
    let procedure = MemoryItem {
        kind: MemoryKind::Procedure,
        task: Some("fiche".into()),
        ..item("m3", "un plan puis des exemples", 3)
    };
    db.remember(&[item("m1", "call Ana", 1), preference, procedure])
        .unwrap();
    let stored: Vec<String> = db
        .conn
        .prepare("SELECT kind FROM memory_items ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<std::result::Result<_, rusqlite::Error>>()
        .unwrap();
    assert_eq!(stored, ["request", "preference", "procedure"]);
}

#[test]
fn replacing_a_procedure_updates_its_search_entry_in_place() {
    let mut db = with_session();
    let procedure = |id: &str, task: &str, content: &str, at: u64| MemoryItem {
        id: MemoryId::new(id),
        kind: MemoryKind::Procedure,
        content: content.into(),
        task: Some(task.into()),
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    };
    db.remember(&[procedure("p1", "fiche", "un plan", 1)])
        .unwrap();
    db.remember(&[procedure("p2", "Fiches", "un plan puis des exemples", 2)])
        .unwrap();
    let listed = db.list_memory(None, page(10)).unwrap();
    assert_eq!(
        listed.items,
        [procedure("p1", "Fiches", "un plan puis des exemples", 2)]
    );
    assert_eq!(search_entries(&db), 1);
}

#[test]
fn unknown_memory_kind_is_an_error() {
    let db = Database::open_in_memory().unwrap();
    db.conn
        .execute(
            "INSERT INTO memory_items (id, kind, content, created_at_ms) VALUES ('m1', 'bogus', 'x', 0)",
            [],
        )
        .unwrap();
    assert!(matches!(
        db.list_memory(None, page(10)),
        Err(StorageError::Sqlite(_))
    ));
    assert!(matches!(db.recall("x", 4), Err(StorageError::Sqlite(_))));
}

#[test]
fn negative_timestamp_is_an_error() {
    let db = Database::open_in_memory().unwrap();
    db.conn
        .execute(
            "INSERT INTO memory_items (id, kind, content, created_at_ms) VALUES ('m1', 'request', 'x', -5)",
            [],
        )
        .unwrap();
    assert!(matches!(
        db.list_memory(None, page(10)),
        Err(StorageError::Sqlite(_))
    ));
}
