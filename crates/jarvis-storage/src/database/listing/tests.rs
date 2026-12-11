use super::*;
use crate::database::fixtures::session;
use jarvis_protocol::{HISTORY_PREVIEW_CHARS, PageSize};

#[test]
fn list_pages_and_filters() {
    let mut db = Database::open_in_memory().unwrap();
    db.save_session(&session("old", &["rappel 50% fait"], 1_000))
        .unwrap();
    db.save_session(&session("mid", &["météo"], 2_000)).unwrap();
    db.save_session(&session("new", &["mail à Paul"], 3_000))
        .unwrap();

    let HistoryPage {
        sessions: page,
        next: more,
    } = db
        .list_sessions(&HistoryQuery {
            limit: PageSize::new(2).unwrap(),
            ..HistoryQuery::default()
        })
        .unwrap();
    let ids: Vec<_> = page.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["new", "mid"]);
    let next = more.unwrap();
    assert_eq!(next, HistoryCursor::after(&page[1]));

    let HistoryPage {
        sessions: page,
        next: more,
    } = db
        .list_sessions(&HistoryQuery {
            after: Some(&next),
            limit: PageSize::new(2).unwrap(),
            ..HistoryQuery::default()
        })
        .unwrap();
    assert_eq!(
        page.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["old"]
    );
    assert_eq!(more, None);

    let HistoryPage { sessions: page, .. } = db
        .list_sessions(&HistoryQuery {
            query: Some("MAIL"),
            ..HistoryQuery::default()
        })
        .unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].turn_count, 1);

    // `%` is literal, not a wildcard.
    let HistoryPage { sessions: page, .. } = db
        .list_sessions(&HistoryQuery {
            query: Some("50%"),
            ..HistoryQuery::default()
        })
        .unwrap();
    assert_eq!(
        page.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["old"]
    );
}

#[test]
fn sessions_of_the_same_instant_across_a_page_boundary_are_all_listed() {
    // JAR-69: with a time alone as the boundary, "b" (same millisecond
    // as "a", the last of page 1) was skipped.
    let mut db = Database::open_in_memory().unwrap();
    for id in ["a", "b", "c"] {
        db.save_session(&session(id, &["même instant"], 2_000))
            .unwrap();
    }
    db.save_session(&session("old", &["avant"], 1_000)).unwrap();

    let mut listed = Vec::new();
    let mut after = None;
    loop {
        let HistoryPage {
            sessions: page,
            next,
        } = db
            .list_sessions(&HistoryQuery {
                after: after.as_ref(),
                limit: PageSize::new(1).unwrap(),
                ..HistoryQuery::default()
            })
            .unwrap();
        listed.extend(page.into_iter().map(|s| s.id.as_str().to_owned()));
        match next {
            Some(cursor) => after = Some(cursor),
            None => break,
        }
    }
    assert_eq!(listed, ["a", "b", "c", "old"]);
}

#[test]
fn search_ignores_the_case_of_letters_beyond_ascii() {
    let mut db = Database::open_in_memory().unwrap();
    db.save_session(&session("weather", &["météo à Lyon"], 1_000))
        .unwrap();
    db.save_session(&session("letter", &["Écrire une lettre"], 2_000))
        .unwrap();
    let search = |query| {
        db.list_sessions(&HistoryQuery {
            query: Some(query),
            ..HistoryQuery::default()
        })
        .unwrap()
        .sessions
        .into_iter()
        .map(|session| session.id.as_str().to_owned())
        .collect::<Vec<_>>()
    };
    assert_eq!(search("MÉTÉO"), ["weather"]);
    assert_eq!(search("Écrire"), ["letter"]);
    // The same letters typed decomposed, as macOS may give them.
    assert_eq!(search("e\u{301}crire"), ["letter"]);
}

#[test]
fn search_covers_only_the_first_request() {
    // The documented contract of `history.list` (ADR-0012): the preview
    // of the first request is searched, not later requests nor answers.
    let mut db = Database::open_in_memory().unwrap();
    db.save_session(&session("s1", &["météo à Lyon", "et Paris ?"], 1_000))
        .unwrap();
    let search = |q| {
        db.list_sessions(&HistoryQuery {
            query: Some(q),
            ..HistoryQuery::default()
        })
        .unwrap()
        .sessions
        .len()
    };
    assert_eq!(search("lyon"), 1);
    assert_eq!(search("Paris"), 0);
    assert_eq!(search("ok"), 0);
}

#[test]
fn preview_is_cut_at_120_characters() {
    let mut db = Database::open_in_memory().unwrap();
    let long = "é".repeat(200);
    db.save_session(&session("s1", &[&long], 1_000)).unwrap();
    let HistoryPage { sessions: page, .. } = db.list_sessions(&HistoryQuery::default()).unwrap();
    assert_eq!(page[0].preview.chars().count(), HISTORY_PREVIEW_CHARS);
}

#[test]
fn an_underscore_in_the_query_is_literal() {
    let mut db = Database::open_in_memory().unwrap();
    db.save_session(&session("under", &["a_b"], 1_000)).unwrap();
    db.save_session(&session("any", &["axb"], 2_000)).unwrap();

    let HistoryPage { sessions: page, .. } = db
        .list_sessions(&HistoryQuery {
            query: Some("a_b"),
            ..HistoryQuery::default()
        })
        .unwrap();
    assert_eq!(
        page.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["under"]
    );
}

#[test]
fn a_backslash_in_the_query_is_literal() {
    let mut db = Database::open_in_memory().unwrap();
    db.save_session(&session("path", &["C:\\temp"], 1_000))
        .unwrap();
    db.save_session(&session("plain", &["C:temp"], 2_000))
        .unwrap();

    let HistoryPage { sessions: page, .. } = db
        .list_sessions(&HistoryQuery {
            query: Some("C:\\temp"),
            ..HistoryQuery::default()
        })
        .unwrap();
    assert_eq!(
        page.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["path"]
    );
}

#[test]
fn a_listed_session_with_a_negative_time_is_an_error() {
    let mut db = Database::open_in_memory().unwrap();
    let saved = session("s1", &["a"], 1_000);
    db.save_session(&saved).unwrap();
    db.conn
        .execute("UPDATE sessions SET updated_at_ms = -1", [])
        .unwrap();

    assert!(matches!(
        db.list_sessions(&HistoryQuery::default()),
        Err(crate::StorageError::Sqlite(_))
    ));
}
