//! A history to browse in the HUD's demo mode: past
//! conversations recorded in a [`MockSessionStore`], and the answers the
//! store gives to every `history.list`, `history.get`, `history.resume` and
//! `history.delete` the history screen sends while it is scrolled, searched
//! and acted on. `cargo test` writes each set as
//! a JSON fixture under `fixtures/exchanges/`; the demo answers a command
//! with the outcome recorded for that exact command, never with one written
//! by hand.

use crate::units::Timestamp;
use serde::Serialize;
use serde_json::json;

mod pasts;

use super::outcomes;
use super::stores::MockSessionStore;
use crate::command::{Command, CommandError, CommandOutcome};
use crate::history::{HistoryCursor, HistoryQuery, PageSize, SessionHead};
use crate::ids::{ModelProfileId, PluginId, SessionId, ToolCallId, TurnId};
use crate::tool::{ToolCall, ToolContent, ToolOutcome, ToolResult};
use crate::traits::{SessionStore, StoreError};
use crate::turn::{Turn, UserInput};
use crate::voice::Lang;
use pasts::PASTS;

/// The demo's « now »: Monday 7 December 2026, 10:15 in Paris (09:15 UTC),
/// in milliseconds since the Unix epoch. The demo's today and yesterday are
/// read from it, never from the machine's clock.
pub const DEMO_NOW_MS: u64 = 1_796_634_900_000;

/// Sessions per `history.list` page: the history screen's
/// `HISTORY_PAGE_SIZE` (`crates/jarvis-shell/src/lib/history/list.svelte.ts`,
/// docs/rules/numbers.md's table), checked by the HUD's tests.
pub const DEMO_PAGE_SIZE: u32 = 30;

/// [`DEMO_PAGE_SIZE`], checked when this crate is compiled.
const DEMO_PAGE: PageSize = match PageSize::new(DEMO_PAGE_SIZE) {
    Some(size) => size,
    None => panic!("DEMO_PAGE_SIZE is not a page size"),
};

/// The searches the demo answers: each prefix of « build », as the history
/// GIF types it, and a text no request contains.
pub const DEMO_QUERIES: [&str; 6] = ["b", "bu", "bui", "buil", "build", "xyz"];

const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 24 * HOUR_MS;
/// Midnight in Paris on the demo's day (23:00 UTC the day before).
const DEMO_MIDNIGHT_MS: u64 = DEMO_NOW_MS - 10 * HOUR_MS - 15 * 60_000;

/// One command and the answer the core gives to it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchange {
    /// The command, as the HUD sends it.
    pub command: Command,
    /// The core's answer.
    pub outcome: CommandOutcome,
}

/// A demo history: its « now » and every exchange it answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchanges {
    /// The demo's now, in milliseconds since the Unix epoch.
    pub now_ms: Timestamp,
    /// The commands answered, each with its answer.
    pub exchanges: Vec<Exchange>,
}

/// A store holding the demo's conversations.
///
/// # Errors
///
/// When the store refuses a turn (never: a mock refuses only when told to).
pub fn demo_store() -> Result<MockSessionStore, StoreError> {
    let store = MockSessionStore::new();
    let plugin = PluginId::new("builtin.files");
    for (index, past) in PASTS.iter().enumerate() {
        let session_id = SessionId::new(format!("demo-session-{index:02}"));
        let at =
            DEMO_MIDNIGHT_MS + past.hour * HOUR_MS + past.minute * 60_000 - past.days_ago * DAY_MS;
        let calls: Vec<ToolCall> = past
            .actions
            .iter()
            .enumerate()
            .map(|(n, (summary, decision))| ToolCall {
                id: ToolCallId::new(format!("demo-call-{index:02}-{n}")),
                plugin_id: plugin.clone(),
                tool: "files.read".into(),
                arguments: json!({}),
                decision: Some(*decision),
                summary: Some((*summary).into()),
                label: None,
            })
            .collect();
        let results = calls
            .iter()
            .map(|call| ToolResult {
                call_id: call.id.clone(),
                content: vec![ToolContent::Text { text: "ok".into() }],
                outcome: ToolOutcome::Done,
                undo: None,
                // As the core words a change with no receipt of its own.
                receipt: (call.decision == Some(crate::verdict::Decision::Ask))
                    .then(|| format!("Fait : {}", call.summary.as_deref().unwrap_or_default())),
                recorded: None,
                names: None,
            })
            .collect();
        let turn = Turn {
            id: TurnId::new(format!("demo-turn-{index:02}")),
            session_id: session_id.clone(),
            input: UserInput::Text {
                attachments: None,
                text: past.request.into(),
            },
            lang: Lang::Fr,
            output: past.answer.into(),
            status: past.status,
            tool_calls: calls,
            tool_results: results,
            latency: None,
            started_at_ms: crate::Timestamp::new(at),
            ended_at_ms: Some(crate::Timestamp::new(at + 4_000)),
        };
        let mut head = SessionHead {
            id: session_id,
            profile: ModelProfileId::new("standard"),
            created_at_ms: crate::Timestamp::new(at),
            updated_at_ms: crate::Timestamp::new(at + 4_000),
        };
        store.save_turn(&head, &turn)?;
        if let Some((request, answer)) = past.follow_up {
            let turn = Turn {
                id: TurnId::new(format!("demo-turn-{index:02}-follow-up")),
                input: UserInput::Text {
                    attachments: None,
                    text: request.into(),
                },
                output: answer.into(),
                tool_calls: Vec::new(),
                tool_results: Vec::new(),
                started_at_ms: crate::Timestamp::new(at + 20_000),
                ended_at_ms: Some(crate::Timestamp::new(at + 24_000)),
                ..turn
            };
            head.updated_at_ms = crate::Timestamp::new(at + 24_000);
            store.save_turn(&head, &turn)?;
        }
    }
    Ok(store)
}

/// The answers `store` gives to every page of each search, from the first
/// one to the last (no search, then each of `queries`), to `history.get`,
/// `history.resume` and `history.delete` of each session listed, and to
/// `profile.list`. The deletes are made last, and empty `store`.
///
/// # Errors
///
/// When `store` refuses a read (a mock told to fail).
pub fn exchanges(store: &MockSessionStore, queries: &[&str]) -> Result<Vec<Exchange>, StoreError> {
    let limit = DEMO_PAGE;
    let mut exchanges = vec![Exchange {
        command: Command::ProfileList,
        outcome: outcomes::profile_list(),
    }];
    for query in searches(queries) {
        let mut after: Option<HistoryCursor> = None;
        loop {
            let page = store.list_sessions(&HistoryQuery {
                query,
                after: after.as_ref(),
                limit,
            })?;
            let sent = std::mem::replace(&mut after, page.next.clone());
            exchanges.push(Exchange {
                command: Command::HistoryList {
                    query: query.map(str::to_owned),
                    after: sent,
                    limit,
                },
                outcome: CommandOutcome::Sessions {
                    sessions: page.sessions,
                    next: page.next,
                },
            });
            if after.is_none() {
                break;
            }
        }
    }
    for session in store.sessions() {
        // Resumed as the core resumes a session its store holds.
        exchanges.push(Exchange {
            command: Command::HistoryResume {
                session_id: session.id.clone(),
            },
            outcome: CommandOutcome::Accepted,
        });
        exchanges.push(Exchange {
            command: Command::HistoryGet {
                session_id: session.id.clone(),
            },
            outcome: CommandOutcome::Session { session },
        });
    }
    // Last: each delete empties the store a little more.
    for session in store.sessions() {
        let outcome = if store.delete_session(&session.id)? {
            CommandOutcome::Accepted
        } else {
            CommandOutcome::Rejected {
                error: CommandError::UnknownSession {
                    session_id: session.id.clone(),
                },
            }
        };
        exchanges.push(Exchange {
            command: Command::HistoryDelete {
                session_id: session.id,
            },
            outcome,
        });
    }
    Ok(exchanges)
}

/// A history the core cannot read: every first page is refused with
/// `history_unavailable`, as the core refuses it when its store fails.
#[must_use]
pub fn unavailable(queries: &[&str]) -> Vec<Exchange> {
    searches(queries)
        .map(|query| Exchange {
            command: Command::HistoryList {
                query: query.map(str::to_owned),
                after: None,
                limit: DEMO_PAGE,
            },
            outcome: CommandOutcome::Rejected {
                error: CommandError::HistoryUnavailable,
            },
        })
        .collect()
}

/// No search, then each of `queries`.
fn searches<'a>(queries: &'a [&'a str]) -> impl Iterator<Item = Option<&'a str>> {
    std::iter::once(None).chain(queries.iter().copied().map(Some))
}

/// Every demo history, by fixture name: the demo's conversations, an
/// empty history, and one the core cannot read.
///
/// # Errors
///
/// As [`demo_store`] and [`exchanges`].
pub fn all() -> Result<Vec<(&'static str, Exchanges)>, StoreError> {
    let set = |exchanges| Exchanges {
        now_ms: crate::Timestamp::new(DEMO_NOW_MS),
        exchanges,
    };
    Ok(vec![
        ("history", set(exchanges(&demo_store()?, &DEMO_QUERIES)?)),
        (
            "history_empty",
            set(exchanges(&MockSessionStore::new(), &DEMO_QUERIES)?),
        ),
        ("history_unavailable", set(unavailable(&DEMO_QUERIES))),
    ])
}

#[cfg(test)]
mod tests {
    use super::{
        Command, CommandOutcome, DEMO_MIDNIGHT_MS, DEMO_NOW_MS, HOUR_MS, HistoryQuery, PASTS,
        SessionId, SessionStore, all, demo_store,
    };

    #[test]
    fn the_demo_now_is_the_morning_of_7_december_2026_in_paris() {
        // 2026-12-07T00:00:00Z is 1_796_601_600 s (`date -u -d @…`).
        assert_eq!(DEMO_NOW_MS, 1_796_601_600_000 + 9 * HOUR_MS + 15 * 60_000);
        assert_eq!(DEMO_MIDNIGHT_MS, 1_796_601_600_000 - HOUR_MS);
    }

    #[test]
    fn the_demo_history_spans_two_pages_and_every_session_is_read() {
        let sets = all().unwrap();
        let (_, history) = &sets[0];
        let pages = |query: Option<&str>| {
            history
                .exchanges
                .iter()
                .filter(|e| matches!(&e.command, Command::HistoryList { query: q, .. } if q.as_deref() == query))
                .count()
        };
        assert_eq!(pages(None), 2);
        assert_eq!(pages(Some("xyz")), 1);
        let gets = history
            .exchanges
            .iter()
            .filter(|e| matches!(e.command, Command::HistoryGet { .. }))
            .count();
        assert_eq!(gets, PASTS.len());
        let acted = |deletes: bool| {
            history
                .exchanges
                .iter()
                .filter(|e| match e.command {
                    Command::HistoryDelete { .. } => deletes,
                    Command::HistoryResume { .. } => !deletes,
                    _ => false,
                })
                .filter(|e| e.outcome == CommandOutcome::Accepted)
                .count()
        };
        assert_eq!(acted(false), PASTS.len(), "each one resumed");
        assert_eq!(acted(true), PASTS.len(), "each one deleted");
    }

    #[test]
    fn a_search_for_build_finds_only_the_requests_that_name_it() {
        let store = demo_store().unwrap();
        let page = store
            .list_sessions(&HistoryQuery {
                query: Some("build"),
                ..HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(page.sessions.len(), 4);
        assert!(
            page.sessions
                .iter()
                .all(|s| s.preview.to_lowercase().contains("build"))
        );
        assert_eq!(page.sessions[0].id, SessionId::new("demo-session-00"));
    }

    /// Writes each demo history as a JSON fixture for the HUD
    /// (`TS_RS_EXPORT_DIR/fixtures/exchanges`), and checks each one.
    #[test]
    fn export_exchanges() {
        crate::mock::fixtures::write("fixtures/exchanges", &all().unwrap());
    }
}
