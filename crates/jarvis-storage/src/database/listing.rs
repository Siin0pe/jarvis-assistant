//! Listing the history (`history.list`, EF-15): one page of past sessions,
//! searched by their preview, paged by key (JAR-69).

use jarvis_protocol::{HistoryCursor, HistoryPage, HistoryQuery, SessionId, SessionSummary};
use rusqlite::params;

use super::preview;
use super::sql::{from_sql, to_sql};
use super::{Database, Db};
use crate::error::Result;

impl Database {
    /// Past sessions matching `filter`, most recent activity first then by
    /// identifier (`history.list`, EF-15), and the cursor of the next page
    /// when more remain.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) or [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn list_sessions(&self, filter: &HistoryQuery<'_>) -> Result<HistoryPage> {
        let limit = filter.limit.get();
        // Keyset paging on (updated_at_ms DESC, id ASC), the listing order:
        // the pair is unique, so a session sharing the last one's
        // millisecond is neither skipped nor listed twice (JAR-69).
        let (after_ms, after_id) = match filter.after {
            Some(cursor) => (
                Some(to_sql(cursor.updated_at_ms)?),
                Some(cursor.session_id.as_str()),
            ),
            None => (None, None),
        };
        // Both sides are folded by Rust: `LIKE` alone folds ASCII's case.
        let pattern = filter
            .query
            .map(|q| format!("%{}%", escape_like(&preview::folded(q))));
        let mut statement = self
            .conn
            .prepare(
                "SELECT s.id, s.preview, s.created_at_ms, s.updated_at_ms,
                    (SELECT COUNT(*) FROM turns t WHERE t.session_id = s.id)
             FROM sessions s
             WHERE (?1 IS NULL
                    OR s.updated_at_ms < ?1
                    OR (s.updated_at_ms = ?1 AND s.id > ?2))
               AND (?3 IS NULL OR s.preview_folded LIKE ?3 ESCAPE '\\')
             ORDER BY s.updated_at_ms DESC, s.id
             LIMIT ?4",
            )
            .db()?;
        let mut sessions = statement
            .query_map(
                params![after_ms, after_id, pattern, i64::from(limit) + 1],
                |row| {
                    Ok(SessionSummary {
                        id: SessionId::new(row.get::<_, String>(0)?),
                        preview: row.get(1)?,
                        // Read as `u32` by rusqlite, which refuses a value out
                        // of range instead of guessing one.
                        turn_count: row.get(4)?,
                        created_at_ms: from_sql(row.get(2)?)?,
                        updated_at_ms: from_sql(row.get(3)?)?,
                    })
                },
            )
            .db()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .db()?;
        let more = sessions.len() > limit as usize;
        sessions.truncate(limit as usize);
        let next = sessions.last().filter(|_| more).map(HistoryCursor::after);
        Ok(HistoryPage { sessions, next })
    }
}

/// Escapes `%`, `_` and `\` for a `LIKE … ESCAPE '\'` pattern.
fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

#[cfg(test)]
mod tests {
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
        let HistoryPage { sessions: page, .. } =
            db.list_sessions(&HistoryQuery::default()).unwrap();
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
}
