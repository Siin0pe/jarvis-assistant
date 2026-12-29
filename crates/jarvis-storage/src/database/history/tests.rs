use super::{Database, SessionId};
use crate::database::fixtures::{head, save, session};
use jarvis_protocol::{HistoryQuery, LatencyStats, MemoryId, MemoryItem, MemoryKind, PageSize};

#[test]
fn session_round_trips() {
    let mut db = Database::open_in_memory().unwrap();
    let saved = session("s1", &["météo à Lyon", "et demain ?", "merci"], 1_000);
    save(&mut db, &saved).unwrap();
    assert_eq!(db.load_session(&saved.id).unwrap(), Some(saved));
    assert_eq!(db.load_session(&SessionId::new("missing")).unwrap(), None);
}

#[test]
fn saving_a_turn_again_updates_it_in_place() {
    let mut db = Database::open_in_memory().unwrap();
    let mut saved = session("s1", &["a", "b"], 1_000);
    for turn in &saved.turns {
        db.save_turn(&head(&saved), turn).unwrap();
    }
    // The first word of « a » was heard after its end.
    saved.turns[0].latency = Some(LatencyStats {
        first_token_ms: Some(jarvis_protocol::Millis::new(5)),
        first_word_ms: Some(jarvis_protocol::Millis::new(900)),
        total_ms: jarvis_protocol::Millis::new(10),
    });
    saved.updated_at_ms = jarvis_protocol::Timestamp::new(3_000);
    db.save_turn(&head(&saved), &saved.turns[0]).unwrap();

    let loaded = db.load_session(&saved.id).unwrap().unwrap();
    assert_eq!(loaded, saved, "updated, not added, and still first");
    let count: i64 = db
        .conn
        .query_row("SELECT COUNT(*) FROM turns", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2);
}

#[test]
fn a_turn_never_moves_to_another_session() {
    let mut db = Database::open_in_memory().unwrap();
    let first = session("s1", &["a"], 1_000);
    db.save_turn(&head(&first), &first.turns[0]).unwrap();
    let other = session("s2", &["b"], 2_000);
    let mut stolen = first.turns[0].clone();
    stolen.output = "changed".into();
    db.save_turn(&head(&other), &stolen).unwrap();

    assert_eq!(db.load_session(&first.id).unwrap(), Some(first));
    assert_eq!(db.load_session(&other.id).unwrap().unwrap().turns, []);
}

#[test]
fn the_history_survives_a_restart() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("jarvis.db");
    let saved = session("s1", &["météo à Lyon", "et demain ?"], 1_000);
    {
        let mut db = Database::open(&file).unwrap();
        for turn in &saved.turns {
            db.save_turn(&head(&saved), turn).unwrap();
        }
    }
    let db = Database::open(&file).unwrap();
    assert_eq!(db.load_session(&saved.id).unwrap(), Some(saved));
    let page = db.list_sessions(&HistoryQuery::default()).unwrap();
    assert_eq!(page.sessions.len(), 1);
    assert_eq!(page.sessions[0].preview, "météo à Lyon");
}

#[test]
fn the_creation_time_of_a_session_never_changes_once_stored() {
    let mut db = Database::open_in_memory().unwrap();
    save(&mut db, &session("s1", &["a"], 1_000)).unwrap();
    let mut later = session("s1", &["a"], 5_000);
    later.updated_at_ms = jarvis_protocol::Timestamp::new(6_000);
    save(&mut db, &later).unwrap();

    let loaded = db.load_session(&later.id).unwrap().unwrap();
    assert_eq!(
        (loaded.created_at_ms.get(), loaded.updated_at_ms.get()),
        (1_000, 6_000)
    );
}

#[test]
fn deleting_a_session_removes_its_turns_and_keeps_its_memory_unsourced() {
    let mut db = Database::open_in_memory().unwrap();
    let gone = session("s1", &["a", "b"], 1_000);
    let kept = session("s2", &["c"], 2_000);
    save(&mut db, &gone).unwrap();
    save(&mut db, &kept).unwrap();
    let taught = MemoryItem {
        id: MemoryId::new("m1"),
        kind: MemoryKind::Preference,
        content: "café sans sucre".into(),
        task: None,
        source_session: Some(gone.id.clone()),
        created_at_ms: jarvis_protocol::Timestamp::new(1_500),
    };
    db.remember(std::slice::from_ref(&taught)).unwrap();

    assert!(db.delete_session(&gone.id).unwrap());

    assert_eq!(db.load_session(&gone.id).unwrap(), None);
    let turns: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM turns WHERE session_id = ?1",
            [gone.id.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(turns, 0, "its turns went with it");
    assert_eq!(db.load_session(&kept.id).unwrap(), Some(kept));
    let memory = db
        .list_memory(None, PageSize::new(10).unwrap())
        .unwrap()
        .items;
    assert_eq!(memory.len(), 1, "what it taught stays");
    assert_eq!(memory[0].source_session, None);
    let page = db.list_sessions(&HistoryQuery::default()).unwrap();
    assert_eq!(page.sessions.len(), 1);
}

#[test]
fn deleting_an_unknown_session_says_so() {
    let db = Database::open_in_memory().unwrap();
    assert!(!db.delete_session(&SessionId::new("missing")).unwrap());
}

#[test]
fn a_turn_whose_json_cannot_be_read_is_an_error() {
    // A database changed outside Jarvis: the turn is refused, never
    // silently dropped from the conversation.
    let mut db = Database::open_in_memory().unwrap();
    let saved = session("s1", &["a"], 1_000);
    save(&mut db, &saved).unwrap();
    db.conn
        .execute("UPDATE turns SET data = 'not json'", [])
        .unwrap();

    assert!(matches!(
        db.load_session(&saved.id),
        Err(crate::StorageError::Json(_))
    ));
}

#[test]
fn a_negative_creation_time_in_the_database_is_an_error() {
    let mut db = Database::open_in_memory().unwrap();
    let saved = session("s1", &["a"], 1_000);
    save(&mut db, &saved).unwrap();
    db.conn
        .execute("UPDATE sessions SET created_at_ms = -1", [])
        .unwrap();

    assert!(matches!(
        db.load_session(&saved.id),
        Err(crate::StorageError::Sqlite(_))
    ));
}
