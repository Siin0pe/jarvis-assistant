//! Sessions and turns (spec §6.2, DCD §7).

use crate::units::{Millis, Timestamp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::attachment::AttachedFiles;
use crate::history::HISTORY_PREVIEW_CHARS;
use crate::ids::{ModelProfileId, PluginId, SessionId, TurnId};
use crate::tool::{ToolCall, ToolResult};
use crate::voice::Lang;

/// Name of the `tracing` span the orchestrator opens around each turn, with
/// the turn's id in its `turn_id` field (ENF-10).
///
/// The span is opened at the `ERROR` level, so that a level filter such as
/// `RUST_LOG=warn` keeps it. The application's logger
/// (`jarvis_storage::logs`) enables a span of this name at that level
/// whatever its filter says, so every line of a turn that the filter lets
/// through carries its `turn_id`, also under a filter that names only
/// another crate (`jarvis_model=debug`).
pub const TURN_SPAN: &str = "turn";

/// What the user asked, and how (EF-02).
///
/// Built by the core: `turn.submit` carries only text and attached files
/// ([`Command::TurnSubmit`](crate::Command::TurnSubmit)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// Unknown fields are refused (ADR-0007 §6); every variant has fields, so
// serde applies `deny_unknown_fields` to all of them.
#[serde(
    tag = "source",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum UserInput {
    /// Typed in the HUD or sent by the CLI.
    Text {
        /// The request.
        text: String,
        /// The files attached to it, kept apart from the text the user
        /// wrote; left out when there is none.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        attachments: Option<AttachedFiles>,
    },
    /// Final transcript of an utterance (`voice.final`).
    Voice {
        /// The transcript.
        text: String,
        /// The language it was said in.
        lang: Lang,
    },
    /// A plugin's widget button or radial menu entry (`tool.run`).
    Action {
        /// The plugin.
        plugin_id: PluginId,
        /// The label of the button or entry.
        text: String,
    },
    /// A spoken notice (a reminder of `jarvis.reminders`, a new mail). The
    /// core writes the answer itself ("Rappel : appeler Paul."), without
    /// the model, then keeps listening for the follow-up window, so "c'est
    /// fait" or "dans dix minutes" needs no wake word.
    Notice {
        /// The plugin it comes from, `None` for Jarvis.
        plugin_id: Option<PluginId>,
        /// The text.
        text: String,
    },
}

impl UserInput {
    /// The files attached to the request; none but for a typed one.
    #[must_use]
    pub fn attachments(&self) -> Option<&AttachedFiles> {
        match self {
            Self::Text { attachments, .. } => attachments.as_ref(),
            Self::Voice { .. } | Self::Action { .. } | Self::Notice { .. } => None,
        }
    }

    /// What the history names the request by: its text, or the names of its
    /// files when they were sent alone, cut to [`HISTORY_PREVIEW_CHARS`].
    #[must_use]
    pub fn preview(&self) -> String {
        let cut = |text: &str| text.chars().take(HISTORY_PREVIEW_CHARS).collect();
        match self.attachments() {
            Some(files) if self.text().is_empty() => {
                cut(&files.names().collect::<Vec<_>>().join(", "))
            }
            Some(_) | None => cut(self.text()),
        }
    }

    /// The text of the request, whatever its source.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Text { text, .. }
            | Self::Voice { text, .. }
            | Self::Action { text, .. }
            | Self::Notice { text, .. } => text,
        }
    }
}

/// Where a turn stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TurnStatus {
    /// The engine is working.
    Running,
    /// Suspended until the user answers a validation card.
    WaitingPermission,
    /// Finished normally.
    Done,
    /// Stopped by the user (barge-in, "stop", `turn.interrupt`, a new
    /// request). The partial answer is kept.
    Interrupted,
    /// Stopped by an error.
    Failed,
}

/// Latency measures of a turn, in milliseconds from the end of the request:
/// end of speech (`voice.final`) or the command's arrival.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct LatencyStats {
    /// First text delta from the model.
    pub first_token_ms: Option<Millis>,
    /// First word heard by the user (ENF-01). `None` when the voice is off.
    pub first_word_ms: Option<Millis>,
    /// End of the turn.
    pub total_ms: Millis,
}

/// One request and its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Turn {
    /// Identifier.
    pub id: TurnId,
    /// The session it belongs to.
    pub session_id: SessionId,
    /// What the user asked.
    pub input: UserInput,
    /// Language of the answer: the request's for a spoken one, else
    /// `CoreSettings::language`.
    pub lang: Lang,
    /// The answer text so far; kept when the turn is interrupted.
    pub output: String,
    /// Where it stands.
    pub status: TurnStatus,
    /// The tool calls made, in order.
    pub tool_calls: Vec<ToolCall>,
    /// Their results, in the order they came.
    pub tool_results: Vec<ToolResult>,
    /// Latency measures, once the turn ended.
    pub latency: Option<LatencyStats>,
    /// Start, in milliseconds since the Unix epoch.
    pub started_at_ms: Timestamp,
    /// End, in milliseconds since the Unix epoch.
    pub ended_at_ms: Option<Timestamp>,
}

impl TurnStatus {
    /// Whether the turn is over: done, interrupted or failed.
    #[must_use]
    pub fn is_final(self) -> bool {
        matches!(self, Self::Done | Self::Interrupted | Self::Failed)
    }
}

/// A change of a [`Turn`]'s status that cannot happen.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TurnError {
    /// The turn already ended: an ended turn never ends again, nor runs.
    #[error("turn {turn_id} already ended ({status:?})")]
    AlreadyOver {
        /// The turn.
        turn_id: TurnId,
        /// How it ended.
        status: TurnStatus,
    },
    /// `status` is not an end: a turn ends done, interrupted or failed.
    #[error("{0:?} does not end a turn")]
    NotAnEnd(TurnStatus),
}

impl Turn {
    /// Ends the turn with `status`, its latency measures and the time it
    /// ended, in milliseconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// [`TurnError::AlreadyOver`] when the turn has ended already, and
    /// [`TurnError::NotAnEnd`] when `status` is running or waiting: the
    /// turn is left unchanged.
    pub fn end(
        &mut self,
        status: TurnStatus,
        latency: LatencyStats,
        ended_at_ms: Timestamp,
    ) -> Result<(), TurnError> {
        if self.status.is_final() {
            return Err(TurnError::AlreadyOver {
                turn_id: self.id.clone(),
                status: self.status,
            });
        }
        if !status.is_final() {
            return Err(TurnError::NotAnEnd(status));
        }
        self.status = status;
        self.latency = Some(latency);
        self.ended_at_ms = Some(ended_at_ms);
        Ok(())
    }
}

/// A conversation. Paused, resumed and closed by the core (EF-26, EF-27).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Session {
    /// Identifier.
    pub id: SessionId,
    /// The turns, oldest first.
    pub turns: Vec<Turn>,
    /// Model profile in use.
    pub profile: ModelProfileId,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: Timestamp,
    /// Last activity, in milliseconds since the Unix epoch.
    pub updated_at_ms: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::{
        AttachedFiles, HISTORY_PREVIEW_CHARS, LatencyStats, PluginId, SessionId, Timestamp, Turn,
        TurnError, TurnId, TurnStatus, UserInput,
    };
    use crate::voice::Lang;

    fn running() -> Turn {
        Turn {
            id: TurnId::new("t1"),
            session_id: SessionId::new("s1"),
            input: UserInput::Text {
                attachments: None,
                text: "a".into(),
            },
            lang: Lang::Fr,
            output: String::new(),
            status: TurnStatus::Running,
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            latency: None,
            started_at_ms: crate::Timestamp::new(1_000),
            ended_at_ms: None,
        }
    }

    const LATENCY: LatencyStats = LatencyStats {
        first_token_ms: Some(crate::Millis::new(10)),
        first_word_ms: None,
        total_ms: crate::Millis::new(50),
    };

    #[test]
    fn a_request_is_named_by_its_text_or_else_by_its_files() {
        let input = |text: &str| UserInput::Text {
            text: text.to_owned(),
            attachments: Some(
                AttachedFiles::try_from(vec![r"C:\a\cours.pdf".into(), "/b/fiche.txt".into()])
                    .unwrap(),
            ),
        };
        assert_eq!(input("Compare").preview(), "Compare");
        assert_eq!(input("").preview(), "cours.pdf, fiche.txt");
        let long = input(&"é".repeat(HISTORY_PREVIEW_CHARS + 1)).preview();
        assert_eq!(long.chars().count(), HISTORY_PREVIEW_CHARS);
    }

    #[test]
    fn a_running_turn_ends_once() {
        let mut turn = running();
        turn.end(TurnStatus::Interrupted, LATENCY, Timestamp::new(1_050))
            .unwrap();
        assert_eq!(turn.status, TurnStatus::Interrupted);
        assert_eq!(turn.latency, Some(LATENCY));
        assert_eq!(turn.ended_at_ms, Some(Timestamp::new(1_050)));

        let ended = turn.clone();
        assert_eq!(
            turn.end(
                TurnStatus::Done,
                LatencyStats::default(),
                Timestamp::new(2_000)
            ),
            Err(TurnError::AlreadyOver {
                turn_id: TurnId::new("t1"),
                status: TurnStatus::Interrupted,
            })
        );
        assert_eq!(turn, ended, "a refused end changes nothing");
    }

    #[test]
    fn a_turn_waiting_for_permission_can_end() {
        let mut turn = running();
        turn.status = TurnStatus::WaitingPermission;
        turn.end(TurnStatus::Done, LATENCY, Timestamp::new(1_050))
            .unwrap();
        assert_eq!(turn.status, TurnStatus::Done);
    }

    #[test]
    fn running_or_waiting_is_not_an_end() {
        for status in [TurnStatus::Running, TurnStatus::WaitingPermission] {
            let mut turn = running();
            assert_eq!(
                turn.end(status, LATENCY, Timestamp::new(1_050)),
                Err(TurnError::NotAnEnd(status))
            );
            assert_eq!(turn, running());
        }
    }

    #[test]
    fn every_input_gives_its_text() {
        let cases = [
            (
                UserInput::Text {
                    attachments: None,
                    text: "typed".into(),
                },
                "typed",
            ),
            (
                UserInput::Voice {
                    text: "spoken".into(),
                    lang: Lang::En,
                },
                "spoken",
            ),
            (
                UserInput::Action {
                    plugin_id: PluginId::new("jarvis.mail"),
                    text: "Envoyer".into(),
                },
                "Envoyer",
            ),
            (
                UserInput::Notice {
                    plugin_id: None,
                    text: "Rappel".into(),
                },
                "Rappel",
            ),
        ];
        for (input, text) in cases {
            assert_eq!(input.text(), text);
        }
    }

    /// The history holds requests written before files could be attached.
    #[test]
    fn a_stored_request_without_files_still_opens_and_is_written_the_same() {
        let stored = r#"{"source":"text","text":"typed"}"#;
        let input: UserInput = serde_json::from_str(stored).unwrap();
        assert_eq!(input.attachments(), None);
        assert_eq!(serde_json::to_string(&input).unwrap(), stored);
    }

    #[test]
    fn only_done_interrupted_or_failed_is_final() {
        for status in [
            TurnStatus::Done,
            TurnStatus::Interrupted,
            TurnStatus::Failed,
        ] {
            assert!(status.is_final(), "{status:?}");
        }
        for status in [TurnStatus::Running, TurnStatus::WaitingPermission] {
            assert!(!status.is_final(), "{status:?}");
        }
    }
}
