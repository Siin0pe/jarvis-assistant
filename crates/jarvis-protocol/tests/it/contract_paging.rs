//! Wire contract of the paged listings (CDC §6.7): `history.list` and
//! `memory.list` page after a cursor on a unique key, in the listing order.

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, HistoryCursor, MemoryCursor, MemoryId, MemoryItem,
    MemoryKind, PageSize, SessionId,
};
use serde_json::json;

#[test]
fn history_pages_with_a_cursor() {
    // The next page starts after a (last activity, session) pair,
    // not a time alone, so sessions sharing a millisecond are not skipped.
    let next = json!({
        "type": "history.list",
        "query": null,
        "after": { "updatedAtMs": 2000, "sessionId": "s1" },
        "limit": 20,
    });
    assert_eq!(
        serde_json::from_value::<Command>(next).unwrap(),
        Command::HistoryList {
            query: None,
            after: Some(HistoryCursor {
                updated_at_ms: jarvis_protocol::Timestamp::new(2_000),
                session_id: SessionId::new("s1"),
            }),
            limit: PageSize::new(20).unwrap(),
        }
    );
    // A page size out of range is refused when the command is read.
    for limit in [0, 101] {
        let wrong = json!({ "type": "history.list", "query": null, "after": null, "limit": limit });
        assert!(serde_json::from_value::<Command>(wrong).is_err(), "{limit}");
    }
    // An unknown cursor field is refused.
    let typo = json!({
        "type": "history.list",
        "query": null,
        "after": { "updatedAtMs": 2000, "sessionId": "s1", "offset": 3 },
        "limit": 20,
    });
    assert!(serde_json::from_value::<Command>(typo).is_err());
}

#[test]
fn memory_pages_with_a_cursor_and_a_total() {
    // Newest first, after a (date, item) pair; the answer counts
    // the whole memory for « 5 souvenirs affichés sur 38 ».
    let next = json!({
        "type": "memory.list",
        "after": { "createdAtMs": 2000, "id": "m1" },
        "limit": 5,
    });
    assert_eq!(
        serde_json::from_value::<Command>(next).unwrap(),
        Command::MemoryList {
            after: Some(MemoryCursor {
                created_at_ms: jarvis_protocol::Timestamp::new(2_000),
                id: MemoryId::new("m1"),
            }),
            limit: PageSize::new(5).unwrap(),
        }
    );
    for limit in [0, 101] {
        let wrong = json!({ "type": "memory.list", "after": null, "limit": limit });
        assert!(serde_json::from_value::<Command>(wrong).is_err(), "{limit}");
    }
    // A command with no page is refused.
    assert!(serde_json::from_value::<Command>(json!({ "type": "memory.list" })).is_err());
    let item = MemoryItem {
        id: MemoryId::new("m2"),
        kind: MemoryKind::Request,
        content: "mets la musique".into(),
        task: None,
        source_session: Some(SessionId::new("s1")),
        created_at_ms: jarvis_protocol::Timestamp::new(1_000),
    };
    let answer = CommandOutcome::Memory {
        next: Some(MemoryCursor::after(&item)),
        items: vec![item],
        total: 38,
    };
    assert_eq!(
        serde_json::to_value(&answer).unwrap(),
        json!({
            "status": "memory",
            "items": [{
                "id": "m2",
                "kind": "request",
                "content": "mets la musique",
                "sourceSession": "s1",
                "createdAtMs": 1000,
            }],
            "total": 38,
            "next": { "createdAtMs": 1000, "id": "m2" },
        })
    );
    assert_eq!(
        serde_json::to_value(CommandOutcome::Rejected {
            error: CommandError::MemoryUnavailable
        })
        .unwrap(),
        json!({ "status": "rejected", "error": { "code": "memory_unavailable" } })
    );
}
