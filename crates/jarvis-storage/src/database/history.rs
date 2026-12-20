//! Sessions and turns: saving, loading and deleting the history (EF-15).
//! Listing it is `listing.rs`'s.

use jarvis_protocol::{
    HISTORY_PREVIEW_CHARS, ModelProfileId, Session, SessionHead, SessionId, Turn,
};
use rusqlite::{OptionalExtension, Transaction, params};

use super::Database;
use super::preview;
use super::sql::Db;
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
    /// conversation. The session's preview is its first turn's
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
mod tests;
