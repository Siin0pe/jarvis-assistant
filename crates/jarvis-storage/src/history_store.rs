//! [`HistoryStore`]: the conversations in `jarvis.db`, behind the
//! protocol's [`SessionStore`] port, for the core's `SessionManager`:
//! each turn recorded as it ends, and the history read back for
//! `history.list` and `history.get`, and deleted for `history.delete`
//! (EF-15).

use std::path::Path;

use jarvis_protocol::{
    HistoryPage, HistoryQuery, Session, SessionHead, SessionId, SessionStore, StoreError, Turn,
};
use parking_lot::Mutex;

use crate::database::Database;
use crate::error::Result;

/// The sessions of one `jarvis.db`.
///
/// One connection, used by one call at a time: `rusqlite::Connection` is
/// not `Sync`, and the core records one turn at a time anyway. Every call
/// blocks on SQLite: an async caller runs it on a blocking thread.
#[derive(Debug)]
pub struct HistoryStore {
    db: Mutex<Database>,
}

impl HistoryStore {
    /// The sessions of the database at `path`, created or brought up to
    /// date as [`Database::open`] does.
    ///
    /// # Errors
    ///
    /// Same as [`Database::open`].
    pub fn open(path: &Path) -> Result<Self> {
        Database::open(path).map(Self::new)
    }

    /// The sessions of `db`.
    #[must_use]
    pub fn new(db: Database) -> Self {
        Self { db: Mutex::new(db) }
    }
}

impl SessionStore for HistoryStore {
    fn save_turn(&self, session: &SessionHead, turn: &Turn) -> std::result::Result<(), StoreError> {
        self.db
            .lock()
            .save_turn(session, turn)
            .map_err(|err| StoreError::Write(err.to_string()))
    }

    fn load_session(&self, id: &SessionId) -> std::result::Result<Option<Session>, StoreError> {
        self.db
            .lock()
            .load_session(id)
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn list_sessions(
        &self,
        query: &HistoryQuery<'_>,
    ) -> std::result::Result<HistoryPage, StoreError> {
        self.db
            .lock()
            .list_sessions(query)
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn delete_session(&self, id: &SessionId) -> std::result::Result<bool, StoreError> {
        self.db
            .lock()
            .delete_session(id)
            .map_err(|err| StoreError::Write(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Database, HistoryQuery, HistoryStore, SessionHead, SessionId, SessionStore, Turn};
    use jarvis_protocol::{Lang, ModelProfileId, TurnId, TurnStatus, UserInput};

    #[test]
    fn records_and_reads_back_through_the_port() {
        let store: &dyn SessionStore = &HistoryStore::new(Database::open_in_memory().unwrap());
        let head = SessionHead {
            id: SessionId::new("s1"),
            profile: ModelProfileId::new("local"),
            created_at_ms: jarvis_protocol::Timestamp::new(1_000),
            updated_at_ms: jarvis_protocol::Timestamp::new(1_010),
        };
        let turn = Turn {
            id: TurnId::new("t1"),
            session_id: head.id.clone(),
            input: UserInput::Text {
                attachments: None,
                text: "bonjour".into(),
            },
            lang: Lang::Fr,
            output: "salut".into(),
            status: TurnStatus::Done,
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            latency: None,
            started_at_ms: jarvis_protocol::Timestamp::new(1_000),
            ended_at_ms: Some(jarvis_protocol::Timestamp::new(1_010)),
        };
        store.save_turn(&head, &turn).unwrap();

        let session = store.load_session(&head.id).unwrap().unwrap();
        assert_eq!(session.turns, [turn]);
        assert_eq!(
            session.updated_at_ms,
            jarvis_protocol::Timestamp::new(1_010)
        );
        let page = store.list_sessions(&HistoryQuery::default()).unwrap();
        assert_eq!(page.sessions[0].preview, "bonjour");
        assert_eq!(page.next, None);
        assert_eq!(store.load_session(&SessionId::new("none")).unwrap(), None);

        assert!(store.delete_session(&head.id).unwrap());
        assert_eq!(store.load_session(&head.id).unwrap(), None);
        assert!(!store.delete_session(&head.id).unwrap());
    }
}
