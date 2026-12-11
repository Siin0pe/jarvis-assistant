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
mod tests;
