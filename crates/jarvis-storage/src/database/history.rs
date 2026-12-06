//! Sessions and turns: saving, loading and listing the history (EF-15).

use jarvis_protocol::{
    HISTORY_PREVIEW_CHARS, HistoryCursor, HistoryPage, HistoryQuery, ModelProfileId, Session,
    SessionHead, SessionId, SessionSummary, Turn,
};
use rusqlite::{OptionalExtension, Transaction, params};

use super::Database;
use super::sql::{from_sql, to_sql};
use crate::error::Result;

impl Database {
    /// Saves `session` and all its turns, replacing what was stored.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite), [`StorageError::Json`](crate::StorageError::Json) or
    /// [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn save_session(&mut self, session: &Session) -> Result<()> {
        let tx = self.conn.transaction()?;
        let preview: String = session
            .turns
            .first()
            .map(|turn| {
                turn.input
                    .text()
                    .chars()
                    .take(HISTORY_PREVIEW_CHARS)
                    .collect()
            })
            .unwrap_or_default();
        tx.execute(
            "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET
                profile = excluded.profile,
                preview = excluded.preview,
                updated_at_ms = excluded.updated_at_ms",
            params![
                session.id.as_str(),
                session.profile.as_str(),
                preview,
                to_sql(session.created_at_ms)?,
                to_sql(session.updated_at_ms)?,
            ],
        )?;
        replace_turns(&tx, session)?;
        tx.commit()?;
        Ok(())
    }

    /// Records one turn of a session: creates the session or updates its
    /// profile and last activity, then writes `turn` alone, in place when it
    /// was recorded before (`INSERT … ON CONFLICT (id) DO UPDATE`), else
    /// after the session's last recorded turn. The other turns are not
    /// written again, so a turn costs the same whatever the length of the
    /// conversation (JAR-9). The session's preview is its first turn's
    /// request, set when the session is created.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite), [`StorageError::Json`](crate::StorageError::Json) or
    /// [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn save_turn(&mut self, session: &SessionHead, turn: &Turn) -> Result<()> {
        let tx = self.conn.transaction()?;
        let preview: String = turn
            .input
            .text()
            .chars()
            .take(HISTORY_PREVIEW_CHARS)
            .collect();
        tx.execute(
            "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET
                profile = excluded.profile,
                updated_at_ms = excluded.updated_at_ms",
            params![
                session.id.as_str(),
                session.profile.as_str(),
                preview,
                to_sql(session.created_at_ms)?,
                to_sql(session.updated_at_ms)?,
            ],
        )?;
        // A turn recorded before keeps its position; a new one goes last.
        // Its session cannot change: a turn belongs to one session.
        tx.execute(
            "INSERT INTO turns (id, session_id, position, started_at_ms, data)
             VALUES (?1, ?2,
                     (SELECT COALESCE(MAX(position) + 1, 0) FROM turns WHERE session_id = ?2),
                     ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET
                started_at_ms = excluded.started_at_ms,
                data = excluded.data
             WHERE turns.session_id = excluded.session_id",
            params![
                turn.id.as_str(),
                session.id.as_str(),
                to_sql(turn.started_at_ms)?,
                serde_json::to_string(turn)?,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The session `id` with its turns, oldest first.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) or [`StorageError::Json`](crate::StorageError::Json).
    pub fn load_session(&self, id: &SessionId) -> Result<Option<Session>> {
        let Some((profile, created, updated)) = self
            .conn
            .query_row(
                "SELECT profile, created_at_ms, updated_at_ms FROM sessions WHERE id = ?1",
                [id.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut statement = self
            .conn
            .prepare("SELECT data FROM turns WHERE session_id = ?1 ORDER BY position")?;
        let turns = statement
            .query_map([id.as_str()], |row| row.get::<_, String>(0))?
            .map(|data| Ok(serde_json::from_str::<Turn>(&data?)?))
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(Session {
            id: id.clone(),
            turns,
            profile: ModelProfileId::new(profile),
            created_at_ms: from_sql(created)?,
            updated_at_ms: from_sql(updated)?,
        }))
    }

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
        let pattern = filter.query.map(|q| format!("%{}%", escape_like(q)));
        let mut statement = self.conn.prepare(
            "SELECT s.id, s.preview, s.created_at_ms, s.updated_at_ms,
                    (SELECT COUNT(*) FROM turns t WHERE t.session_id = s.id)
             FROM sessions s
             WHERE (?1 IS NULL
                    OR s.updated_at_ms < ?1
                    OR (s.updated_at_ms = ?1 AND s.id > ?2))
               AND (?3 IS NULL OR s.preview LIKE ?3 ESCAPE '\\')
             ORDER BY s.updated_at_ms DESC, s.id
             LIMIT ?4",
        )?;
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
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let more = sessions.len() > limit as usize;
        sessions.truncate(limit as usize);
        let next = sessions.last().filter(|_| more).map(HistoryCursor::after);
        Ok(HistoryPage { sessions, next })
    }
}

fn replace_turns(tx: &Transaction<'_>, session: &Session) -> Result<()> {
    tx.execute(
        "DELETE FROM turns WHERE session_id = ?1",
        [session.id.as_str()],
    )?;
    let mut insert = tx.prepare(
        "INSERT INTO turns (id, session_id, position, started_at_ms, data)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (position, turn) in (0_i64..).zip(&session.turns) {
        insert.execute(params![
            turn.id.as_str(),
            session.id.as_str(),
            position,
            to_sql(turn.started_at_ms)?,
            serde_json::to_string(turn)?,
        ])?;
    }
    Ok(())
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
    use jarvis_protocol::{Lang, LatencyStats, PageSize, TurnId, TurnStatus, UserInput};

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
            started_at_ms: at,
            ended_at_ms: Some(at + 10),
        }
    }

    fn session(id: &str, texts: &[&str], updated: u64) -> Session {
        Session {
            id: SessionId::new(id),
            turns: (0_u64..)
                .zip(texts)
                .map(|(i, text)| turn(id, &format!("{id}-t{i}"), text, updated + i))
                .collect(),
            profile: ModelProfileId::new("local"),
            created_at_ms: updated,
            updated_at_ms: updated,
        }
    }

    #[test]
    fn session_round_trips() {
        let mut db = Database::open_in_memory().unwrap();
        let saved = session("s1", &["météo à Lyon", "et demain ?"], 1_000);
        db.save_session(&saved).unwrap();
        assert_eq!(db.load_session(&saved.id).unwrap(), Some(saved));
        assert_eq!(db.load_session(&SessionId::new("missing")).unwrap(), None);
    }

    fn head(session: &Session) -> SessionHead {
        SessionHead {
            id: session.id.clone(),
            profile: session.profile.clone(),
            created_at_ms: session.created_at_ms,
            updated_at_ms: session.updated_at_ms,
        }
    }

    #[test]
    fn turns_saved_one_by_one_give_the_session_saved_whole() {
        let whole = session("s1", &["météo à Lyon", "et demain ?", "merci"], 1_000);
        let mut by_turn = Database::open_in_memory().unwrap();
        for turn in &whole.turns {
            by_turn.save_turn(&head(&whole), turn).unwrap();
        }
        let mut at_once = Database::open_in_memory().unwrap();
        at_once.save_session(&whole).unwrap();

        let loaded = by_turn.load_session(&whole.id).unwrap();
        assert_eq!(loaded, Some(whole.clone()));
        assert_eq!(loaded, at_once.load_session(&whole.id).unwrap());
        assert_eq!(
            by_turn.list_sessions(&HistoryQuery::default()).unwrap(),
            at_once.list_sessions(&HistoryQuery::default()).unwrap(),
            "same preview and turn count"
        );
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
            first_token_ms: Some(5),
            first_word_ms: Some(900),
            total_ms: 10,
        });
        saved.updated_at_ms = 3_000;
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
    fn saving_again_replaces_turns() {
        let mut db = Database::open_in_memory().unwrap();
        db.save_session(&session("s1", &["a", "b", "c"], 1_000))
            .unwrap();
        let mut shorter = session("s1", &["a"], 1_000);
        shorter.updated_at_ms = 2_000;
        db.save_session(&shorter).unwrap();
        assert_eq!(db.load_session(&shorter.id).unwrap(), Some(shorter));

        // The creation time of a session never changes once stored.
        let mut later = session("s1", &["a"], 5_000);
        later.updated_at_ms = 6_000;
        db.save_session(&later).unwrap();
        let loaded = db.load_session(&later.id).unwrap().unwrap();
        assert_eq!((loaded.created_at_ms, loaded.updated_at_ms), (1_000, 6_000));
    }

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
}
