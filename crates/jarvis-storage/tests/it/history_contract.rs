//! The history through the public API: what a turn saves, the
//! bounds of a timestamp, and the errors the port reports.

use jarvis_protocol::{
    HistoryCursor, HistoryQuery, Lang, ModelProfileId, PageSize, Session, SessionHead, SessionId,
    SessionStore, StoreError, Turn, TurnId, TurnStatus, UserInput,
};
use jarvis_storage::{Database, HistoryStore, StorageError};

fn turn(session: &str, id: &str, text: &str, at: u64) -> Turn {
    Turn {
        id: TurnId::new(id),
        session_id: SessionId::new(session),
        input: UserInput::Text { text: text.into() },
        lang: Lang::Fr,
        output: "ok".into(),
        status: TurnStatus::Done,
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        latency: None,
        started_at_ms: jarvis_protocol::Timestamp::new(at),
        ended_at_ms: Some(jarvis_protocol::Timestamp::new(at + 10)),
    }
}

fn session(id: &str, texts: &[&str], at: u64) -> Session {
    Session {
        id: SessionId::new(id),
        turns: (0_u64..)
            .zip(texts)
            .map(|(i, text)| turn(id, &format!("{id}-t{i}"), text, at + i))
            .collect(),
        profile: ModelProfileId::new("local"),
        created_at_ms: jarvis_protocol::Timestamp::new(at),
        updated_at_ms: jarvis_protocol::Timestamp::new(at),
    }
}

fn head(session: &Session) -> SessionHead {
    SessionHead {
        id: session.id.clone(),
        profile: session.profile.clone(),
        created_at_ms: session.created_at_ms,
        updated_at_ms: session.updated_at_ms,
    }
}

/// Records `session` turn by turn, as the product does.
fn save(db: &mut Database, session: &Session) -> Result<(), StorageError> {
    let head = head(session);
    session
        .turns
        .iter()
        .try_for_each(|turn| db.save_turn(&head, turn))
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: the size is a constant within range"
)]
fn page(size: u32) -> PageSize {
    PageSize::new(size).unwrap()
}

#[test]
fn a_page_that_holds_every_session_has_no_next() {
    let mut db = Database::open_in_memory().unwrap();
    save(&mut db, &session("s1", &["a"], 1_000)).unwrap();
    save(&mut db, &session("s2", &["b"], 2_000)).unwrap();

    let listed = db
        .list_sessions(&HistoryQuery {
            limit: page(2),
            ..HistoryQuery::default()
        })
        .unwrap();
    assert_eq!(listed.sessions.len(), 2);
    assert_eq!(
        listed.next, None,
        "a page with nothing after it has no cursor"
    );
}

#[test]
fn a_turn_creates_its_session_with_the_request_as_its_preview() {
    let mut db = Database::open_in_memory().unwrap();
    let whole = session("s1", &["bonjour"], 1_000);
    db.save_turn(&head(&whole), &whole.turns[0]).unwrap();

    let listed = db.list_sessions(&HistoryQuery::default()).unwrap();
    assert_eq!(listed.sessions.len(), 1);
    assert_eq!(listed.sessions[0].preview, "bonjour");
    assert_eq!(listed.sessions[0].turn_count, 1);
    assert_eq!(db.load_session(&whole.id).unwrap(), Some(whole));
}

#[test]
fn saving_a_turn_updates_the_profile_and_activity_but_not_the_preview() {
    let mut db = Database::open_in_memory().unwrap();
    let first = session("s1", &["first"], 1_000);
    db.save_turn(&head(&first), &first.turns[0]).unwrap();

    let mut later = head(&first);
    later.profile = ModelProfileId::new("other");
    later.updated_at_ms = jarvis_protocol::Timestamp::new(2_000);
    let second = turn("s1", "t2", "second", 1_900);
    db.save_turn(&later, &second).unwrap();

    let listed = db.list_sessions(&HistoryQuery::default()).unwrap();
    assert_eq!(listed.sessions[0].preview, "first", "set when created");
    assert_eq!(listed.sessions[0].turn_count, 2);
    assert_eq!(
        listed.sessions[0].updated_at_ms,
        jarvis_protocol::Timestamp::new(2_000)
    );
    let loaded = db.load_session(&first.id).unwrap().unwrap();
    assert_eq!(loaded.profile, ModelProfileId::new("other"));
    assert_eq!(loaded.turns, [first.turns[0].clone(), second]);
}

#[test]
fn a_creation_time_above_i64_is_refused_and_saves_nothing() {
    let mut db = Database::open_in_memory().unwrap();
    let too_late = Session {
        created_at_ms: jarvis_protocol::Timestamp::new(u64::MAX),
        ..session("s1", &["a"], 1_000)
    };

    assert!(matches!(
        db.save_turn(&head(&too_late), &too_late.turns[0]),
        Err(StorageError::Timestamp(u64::MAX))
    ));
    assert_eq!(
        db.list_sessions(&HistoryQuery::default()).unwrap().sessions,
        []
    );
    assert_eq!(db.load_session(&too_late.id).unwrap(), None);
}

#[test]
fn a_turn_started_above_i64_is_refused_and_leaves_no_session() {
    let mut db = Database::open_in_memory().unwrap();
    let whole = session("s1", &["a"], 1_000);
    let mut too_late = whole.turns[0].clone();
    too_late.started_at_ms = jarvis_protocol::Timestamp::new(u64::MAX);

    assert!(matches!(
        db.save_turn(&head(&whole), &too_late),
        Err(StorageError::Timestamp(u64::MAX))
    ));
    assert_eq!(db.load_session(&whole.id).unwrap(), None);
    assert_eq!(
        db.list_sessions(&HistoryQuery::default()).unwrap().sessions,
        []
    );
}

#[test]
fn a_cursor_above_i64_is_refused_when_listing() {
    let mut db = Database::open_in_memory().unwrap();
    save(&mut db, &session("s1", &["a"], 1_000)).unwrap();
    let cursor = HistoryCursor {
        updated_at_ms: jarvis_protocol::Timestamp::new(u64::MAX),
        session_id: SessionId::new("s1"),
    };

    assert!(matches!(
        db.list_sessions(&HistoryQuery {
            after: Some(&cursor),
            ..HistoryQuery::default()
        }),
        Err(StorageError::Timestamp(u64::MAX))
    ));
}

#[test]
fn the_history_store_opens_the_database_file_it_is_given() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("jarvis.db");
    let store = HistoryStore::open(&path).unwrap();

    assert!(path.is_file(), "the database was not created at {path:?}");
    assert_eq!(
        store
            .list_sessions(&HistoryQuery::default())
            .unwrap()
            .sessions,
        []
    );
}

#[test]
fn a_refused_turn_write_is_a_write_error_through_the_port() {
    let store = HistoryStore::new(Database::open_in_memory().unwrap());
    let whole = session("s1", &["a"], 1_000);
    let mut too_late = whole.turns[0].clone();
    too_late.started_at_ms = jarvis_protocol::Timestamp::new(u64::MAX);

    let Err(StoreError::Write(_)) = store.save_turn(&head(&whole), &too_late) else {
        panic!("expected a write error");
    };
}
