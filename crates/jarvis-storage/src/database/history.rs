//! Sessions and turns: saving, loading and deleting the history (EF-15).
//! Listing it is `listing.rs`'s.

use jarvis_protocol::{
    HISTORY_PREVIEW_CHARS, ModelProfileId, Session, SessionHead, SessionId, Turn,
};
use rusqlite::{OptionalExtension, Transaction, params};

use super::preview;
use super::sql::{from_sql, to_sql};
use super::{Database, Db};
use crate::error::Result;

impl Database {
    /// Saves `session` and all its turns, replacing what was stored.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite), [`StorageError::Json`](crate::StorageError::Json) or
    /// [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn save_session(&mut self, session: &Session) -> Result<()> {
        let tx = self.conn.transaction().db()?;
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
            "INSERT INTO sessions (id, profile, preview, preview_folded, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET
                profile = excluded.profile,
                preview = excluded.preview,
                preview_folded = excluded.preview_folded,
                updated_at_ms = excluded.updated_at_ms",
            params![
                session.id.as_str(),
                session.profile.as_str(),
                preview,
                preview::folded(&preview),
                to_sql(session.created_at_ms)?,
                to_sql(session.updated_at_ms)?,
            ],
        ).db()?;
        replace_turns(&tx, session)?;
        tx.commit().db()?;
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
        let tx = self.conn.transaction().db()?;
        let preview: String = turn
            .input
            .text()
            .chars()
            .take(HISTORY_PREVIEW_CHARS)
            .collect();
        tx.execute(
            "INSERT INTO sessions (id, profile, preview, preview_folded, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET
                profile = excluded.profile,
                updated_at_ms = excluded.updated_at_ms",
            params![
                session.id.as_str(),
                session.profile.as_str(),
                preview,
                preview::folded(&preview),
                to_sql(session.created_at_ms)?,
                to_sql(session.updated_at_ms)?,
            ],
        ).db()?;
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
        )
        .db()?;
        tx.commit().db()?;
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
            .optional()
            .db()?
        else {
            return Ok(None);
        };
        let mut statement = self
            .conn
            .prepare("SELECT data FROM turns WHERE session_id = ?1 ORDER BY position")
            .db()?;
        let turns = statement
            .query_map([id.as_str()], |row| row.get::<_, String>(0))
            .db()?
            .map(|data| Ok(serde_json::from_str::<Turn>(&data.db()?)?))
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(Session {
            id: id.clone(),
            turns,
            profile: ModelProfileId::new(profile),
            created_at_ms: from_sql(created).db()?,
            updated_at_ms: from_sql(updated).db()?,
        }))
    }

    /// Deletes the session `id` and its turns (`ON DELETE CASCADE`); its
    /// memory items stay, their source cleared (`ON DELETE SET NULL`).
    /// `false` when it was never recorded.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn delete_session(&self, id: &SessionId) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM sessions WHERE id = ?1", [id.as_str()])
            .db()?
            > 0)
    }
}

fn replace_turns(tx: &Transaction<'_>, session: &Session) -> Result<()> {
    tx.execute(
        "DELETE FROM turns WHERE session_id = ?1",
        [session.id.as_str()],
    )
    .db()?;
    let mut insert = tx
        .prepare(
            "INSERT INTO turns (id, session_id, position, started_at_ms, data)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .db()?;
    for (position, turn) in (0_i64..).zip(&session.turns) {
        insert
            .execute(params![
                turn.id.as_str(),
                session.id.as_str(),
                position,
                to_sql(turn.started_at_ms)?,
                serde_json::to_string(turn)?,
            ])
            .db()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::fixtures::session;
    use jarvis_protocol::{HistoryQuery, LatencyStats, MemoryId, MemoryItem, MemoryKind, PageSize};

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
    fn deleting_a_session_removes_its_turns_and_keeps_its_memory_unsourced() {
        let mut db = Database::open_in_memory().unwrap();
        let gone = session("s1", &["a", "b"], 1_000);
        let kept = session("s2", &["c"], 2_000);
        db.save_session(&gone).unwrap();
        db.save_session(&kept).unwrap();
        let taught = MemoryItem {
            id: MemoryId::new("m1"),
            kind: MemoryKind::Preference,
            content: "café sans sucre".into(),
            source_session: Some(gone.id.clone()),
            created_at_ms: 1_500,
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
        db.save_session(&saved).unwrap();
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
        db.save_session(&saved).unwrap();
        db.conn
            .execute("UPDATE sessions SET created_at_ms = -1", [])
            .unwrap();

        assert!(matches!(
            db.load_session(&saved.id),
            Err(crate::StorageError::Sqlite(_))
        ));
    }
}
