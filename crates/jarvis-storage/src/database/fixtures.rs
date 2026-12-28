//! Sessions and turns for the database's tests, shared by `history.rs` and
//! `listing.rs`.

use jarvis_protocol::{
    Lang, ModelProfileId, Session, SessionHead, SessionId, Turn, TurnId, TurnStatus, UserInput,
};

use super::Database;
use crate::error::Result;

/// A turn of `session` asking `text`, started at `at`, answered « ok ».
pub(super) fn turn(session: &str, id: &str, text: &str, at: u64) -> Turn {
    Turn {
        id: TurnId::new(id),
        session_id: SessionId::new(session),
        input: UserInput::Text {
            attachments: None,
            text: text.into(),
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

/// Session `id` with one turn per text, the first started at `updated`.
pub(super) fn session(id: &str, texts: &[&str], updated: u64) -> Session {
    Session {
        id: SessionId::new(id),
        turns: (0_u64..)
            .zip(texts)
            .map(|(i, text)| turn(id, &format!("{id}-t{i}"), text, updated + i))
            .collect(),
        profile: ModelProfileId::new("local"),
        created_at_ms: jarvis_protocol::Timestamp::new(updated),
        updated_at_ms: jarvis_protocol::Timestamp::new(updated),
    }
}

pub(super) fn head(session: &Session) -> SessionHead {
    SessionHead {
        id: session.id.clone(),
        profile: session.profile.clone(),
        created_at_ms: session.created_at_ms,
        updated_at_ms: session.updated_at_ms,
    }
}

/// Records `session` turn by turn, as the product does.
pub(super) fn save(db: &mut Database, session: &Session) -> Result<()> {
    let head = head(session);
    session
        .turns
        .iter()
        .try_for_each(|turn| db.save_turn(&head, turn))
}
