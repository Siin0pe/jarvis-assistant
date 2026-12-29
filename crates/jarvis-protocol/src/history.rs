//! The conversation history (EF-15): how past sessions are listed, and what
//! the [`SessionStore`](crate::SessionStore) port reads and writes.

use crate::units::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{ModelProfileId, SessionId, TurnId};
use crate::voice::Lang;

/// Most items returned by one page: sessions of `history.list`, memory
/// items of `memory.list`.
pub const HISTORY_PAGE_MAX: u32 = 100;

/// Most answered exchanges carried by
/// [`Event::SessionChanged`](crate::Event::SessionChanged) and shown in the
/// full screen's recent exchanges (proposed: LangChain's
/// `ConversationBufferWindowMemory` default `k = 5`).
pub const RECENT_EXCHANGES_MAX: usize = 5;

/// One answered exchange of the open conversation, carried by
/// [`Event::SessionChanged`](crate::Event::SessionChanged) for the full
/// screen's recent exchanges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Exchange {
    /// The turn it came from, so the HUD never lists one turn twice.
    pub turn_id: TurnId,
    /// What the user asked; `None` for a notice spoken by Jarvis.
    pub request: Option<String>,
    /// The answer text, non-empty.
    pub answer: String,
    /// The turn's language ([`Turn::lang`](crate::Turn)).
    pub lang: Lang,
}

/// Longest preview of a session, in characters
/// ([`SessionSummary::preview`]).
pub const HISTORY_PREVIEW_CHARS: usize = 120;

/// Where the next page of `history.list` starts (EF-15): the last session
/// of the previous page.
///
/// Sessions are listed by last activity, newest first, then by identifier:
/// the pair is unique, so two sessions active at the same millisecond on
/// each side of a page boundary are both listed, once each.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HistoryCursor {
    /// Last activity of that session, in milliseconds since the Unix epoch.
    pub updated_at_ms: Timestamp,
    /// That session.
    pub session_id: SessionId,
}

impl HistoryCursor {
    /// The cursor that continues after `session`.
    #[must_use]
    pub fn after(session: &SessionSummary) -> Self {
        Self {
            updated_at_ms: session.updated_at_ms,
            session_id: session.id.clone(),
        }
    }
}

/// A past conversation, as listed by `history.list` (EF-15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SessionSummary {
    /// Identifier, for `history.get`.
    pub id: SessionId,
    /// Beginning of the first request, at most [`HISTORY_PREVIEW_CHARS`]
    /// characters.
    pub preview: String,
    /// Number of turns.
    pub turn_count: u32,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: Timestamp,
    /// Last activity, in milliseconds since the Unix epoch.
    pub updated_at_ms: Timestamp,
}

/// How many items one page holds, sessions of `history.list` or memory
/// items of `memory.list`: 1 to
/// [`HISTORY_PAGE_MAX`], so a page is never empty by request nor unbounded.
/// A number on the wire, refused when read if out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "u32", into = "u32")]
#[ts(export, type = "number")]
pub struct PageSize(u32);

impl TryFrom<u32> for PageSize {
    type Error = String;

    fn try_from(size: u32) -> Result<Self, Self::Error> {
        Self::new(size).ok_or_else(|| format!("page size {size} is not 1 to {HISTORY_PAGE_MAX}"))
    }
}

impl From<PageSize> for u32 {
    fn from(size: PageSize) -> Self {
        size.0
    }
}

impl PageSize {
    /// The largest page, [`HISTORY_PAGE_MAX`] sessions.
    pub const MAX: Self = Self(HISTORY_PAGE_MAX);

    /// A page of `size` sessions; `None` when `size` is 0 or above
    /// [`HISTORY_PAGE_MAX`].
    #[must_use]
    pub const fn new(size: u32) -> Option<Self> {
        // `const`: a constant page size is checked when it is compiled.
        if size >= 1 && size <= HISTORY_PAGE_MAX {
            Some(Self(size))
        } else {
            None
        }
    }

    /// The number of sessions.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }
}

/// Which sessions one `history.list` asks for (EF-15).
///
/// The default lists the most recent sessions, [`HISTORY_PAGE_MAX`] at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HistoryQuery<'a> {
    /// Keeps the sessions whose preview (the first
    /// [`HISTORY_PREVIEW_CHARS`] characters of the
    /// first request) contains this text, case-insensitive for ASCII.
    pub query: Option<&'a str>,
    /// Keeps the sessions listed after this one: `None` for the first page,
    /// then the cursor returned with the previous page.
    pub after: Option<&'a HistoryCursor>,
    /// Most sessions returned.
    pub limit: PageSize,
}

impl Default for HistoryQuery<'_> {
    fn default() -> Self {
        Self {
            query: None,
            after: None,
            limit: PageSize::MAX,
        }
    }
}

/// One page of `history.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryPage {
    /// The sessions, most recent activity first.
    pub sessions: Vec<SessionSummary>,
    /// Where the next page starts; `None` when no older session remains.
    pub next: Option<HistoryCursor>,
}

/// A session as the [`SessionStore`](crate::SessionStore) records it with
/// each turn: everything but its turns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionHead {
    /// Identifier.
    pub id: SessionId,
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
        Exchange, HISTORY_PAGE_MAX, HistoryCursor, HistoryQuery, Lang, PageSize, SessionId,
        SessionSummary, TurnId,
    };

    #[test]
    fn a_page_holds_1_to_100_sessions() {
        assert_eq!(PageSize::new(0), None);
        assert_eq!(PageSize::new(1).map(PageSize::get), Some(1));
        assert_eq!(PageSize::new(HISTORY_PAGE_MAX), Some(PageSize::MAX));
        assert_eq!(PageSize::new(HISTORY_PAGE_MAX + 1), None);
    }

    #[test]
    fn a_page_size_out_of_range_is_refused_when_read() {
        assert_eq!(serde_json::from_str::<PageSize>("20").unwrap().get(), 20);
        assert_eq!(serde_json::to_string(&PageSize::MAX).unwrap(), "100");
        for wrong in ["0", "101", "-1"] {
            assert!(serde_json::from_str::<PageSize>(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_cursor_continues_after_its_session() {
        let session = SessionSummary {
            id: SessionId::new("s1"),
            preview: "une demande".into(),
            turn_count: 2,
            created_at_ms: crate::Timestamp::new(10),
            updated_at_ms: crate::Timestamp::new(20),
        };
        assert_eq!(
            HistoryCursor::after(&session),
            HistoryCursor {
                updated_at_ms: crate::Timestamp::new(20),
                session_id: SessionId::new("s1"),
            }
        );
    }

    #[test]
    fn the_default_history_query_is_the_newest_page() {
        let query = HistoryQuery::default();
        assert_eq!(query.query, None);
        assert_eq!(query.after, None);
        assert_eq!(query.limit, PageSize::MAX);
        assert_eq!(query.limit.get(), HISTORY_PAGE_MAX);
    }

    #[test]
    fn a_page_size_out_of_range_says_its_range() {
        assert_eq!(
            PageSize::try_from(0).unwrap_err(),
            "page size 0 is not 1 to 100"
        );
        assert_eq!(
            PageSize::try_from(HISTORY_PAGE_MAX + 1).unwrap_err(),
            "page size 101 is not 1 to 100"
        );
    }

    #[test]
    fn an_exchange_is_camel_case_and_refuses_unknown_fields() {
        let exchange = Exchange {
            turn_id: TurnId::new("t1"),
            request: Some("Quelle heure est-il ?".into()),
            answer: "Il est 9 h 30.".into(),
            lang: Lang::En,
        };
        let value = serde_json::to_value(&exchange).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "turnId": "t1",
                "request": "Quelle heure est-il ?",
                "answer": "Il est 9 h 30.",
                "lang": "en",
            })
        );
        assert_eq!(serde_json::from_value::<Exchange>(value).unwrap(), exchange);
        let extra = serde_json::json!({
            "turnId": "t1",
            "request": null,
            "answer": "Bonjour.",
            "lang": "fr",
            "extra": true,
        });
        assert!(serde_json::from_value::<Exchange>(extra).is_err());
    }
}
