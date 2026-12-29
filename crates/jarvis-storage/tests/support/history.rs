//! Sessions written as the product writes them, for the integration tests
//! of the history and of the memory.

use jarvis_protocol::{
    Lang, ModelProfileId, Session, SessionHead, SessionId, Turn, TurnId, TurnStatus, UserInput,
};
use jarvis_storage::{Database, StorageError};

pub(crate) fn turn(session: &str, id: &str, text: &str, at: u64) -> Turn {
    Turn {
        id: TurnId::new(id),
        session_id: SessionId::new(session),
        input: UserInput::Text {
            text: text.into(),
            attachments: None,
        },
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

pub(crate) fn session(id: &str, texts: &[&str], at: u64) -> Session {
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

pub(crate) fn head(session: &Session) -> SessionHead {
    SessionHead {
        id: session.id.clone(),
        profile: session.profile.clone(),
        created_at_ms: session.created_at_ms,
        updated_at_ms: session.updated_at_ms,
    }
}

/// Records `session` turn by turn, as the product does.
pub(crate) fn save(db: &mut Database, session: &Session) -> Result<(), StorageError> {
    let head = head(session);
    session
        .turns
        .iter()
        .try_for_each(|turn| db.save_turn(&head, turn))
}
