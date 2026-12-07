//! Scripted messages of the HUD's event feed (JAR-137), as the shell would
//! send them, for the HUD's tests and demo. `cargo test` writes them as JSON
//! fixtures under `fixtures/feed/`.

use crate::command::CoreStatus;
use crate::feed::Feed;
use crate::ids::{SessionId, TurnId};
use crate::turn::{LatencyStats, Session, Turn, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState};

use super::outcomes;

const SESSION: &str = "019af3c2-5d10-7c4e-9b1a-3f2e8d6c4b20";

/// The snapshot a HUD gets after it fell behind while Jarvis answered: 1,500
/// events missed, a first turn ended, a second one running with the text
/// it has answered so far.
#[must_use]
pub fn snapshot_mid_turn() -> Feed {
    let core = outcomes::at_rest();
    let profile = core.profile.clone();
    let running = TurnId::new("019af3c2-7a01-7c4e-9b1a-3f2e8d6c4b22");
    let session_id = SessionId::new(SESSION);
    Feed::Snapshot {
        missed: 1_500,
        seq: 2_600,
        ts_ms: 95_000,
        status: Box::new(CoreStatus {
            listen: ListenState::Active,
            session_id: Some(session_id.clone()),
            active_turn: Some(running.clone()),
            speaking: true,
            ..core
        }),
        session: Some(Session {
            id: session_id.clone(),
            turns: vec![
                Turn {
                    id: TurnId::new("019af3c2-6f00-7c4e-9b1a-3f2e8d6c4b21"),
                    session_id: session_id.clone(),
                    input: UserInput::Text {
                        text: "Quelle heure est-il ?".to_owned(),
                    },
                    lang: Lang::Fr,
                    output: "Il est 9 h 30.".to_owned(),
                    status: TurnStatus::Done,
                    tool_calls: Vec::new(),
                    tool_results: Vec::new(),
                    latency: Some(LatencyStats {
                        first_token_ms: Some(420),
                        first_word_ms: Some(910),
                        total_ms: 1_300,
                    }),
                    started_at_ms: 1_796_636_000_000,
                    ended_at_ms: Some(1_796_636_001_300),
                },
                Turn {
                    id: running,
                    session_id,
                    input: UserInput::Text {
                        text: "Et la météo à Lyon ?".to_owned(),
                    },
                    lang: Lang::Fr,
                    output: "À Lyon, il fait 12 degrés".to_owned(),
                    status: TurnStatus::Running,
                    tool_calls: Vec::new(),
                    tool_results: Vec::new(),
                    latency: None,
                    started_at_ms: 1_796_636_060_000,
                    ended_at_ms: None,
                },
            ],
            profile,
            created_at_ms: 1_796_636_000_000,
            updated_at_ms: 1_796_636_060_000,
        }),
    }
}

/// Every scripted message, by fixture name.
#[must_use]
pub fn all() -> Vec<(&'static str, Feed)> {
    vec![("snapshot_mid_turn", snapshot_mid_turn())]
}

#[cfg(test)]
mod tests {
    /// Writes the messages as JSON fixtures for the HUD, next to the event
    /// streams (`TS_RS_EXPORT_DIR/fixtures/feed`).
    #[test]
    fn export_feed() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir).join("fixtures/feed");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, feed) in super::all() {
            let json = serde_json::to_string_pretty(&feed).unwrap();
            std::fs::write(dir.join(format!("{name}.json")), json + "\n").unwrap();
        }
    }
}
