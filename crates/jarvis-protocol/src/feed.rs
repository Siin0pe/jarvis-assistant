//! The HUD's event feed: what the shell sends the webview over
//! the channel the HUD opens. The first message is a [`Feed::Snapshot`] of
//! the core; then come the bus's events, in `seq` order, in batches. A feed
//! that fell more than the bus keeps behind (1,024 events, ADR-0241) gets a
//! new snapshot instead of the events it missed: never a silent gap.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::command::CoreStatus;
use crate::event::EventEnvelope;
use crate::turn::Session;

/// One message of the HUD's event feed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
// Every variant has fields, so serde applies `deny_unknown_fields` to all
// of them.
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum Feed {
    /// The core's state, to rebuild the HUD's from: first on a new feed,
    /// then after the feed fell behind. The events that follow go on from
    /// `seq`: one numbered `seq` or less is already in the snapshot.
    Snapshot {
        /// Events the feed lost before this snapshot, 0 for the first one.
        missed: u64,
        /// The bus's last `seq` when the snapshot was taken.
        seq: u64,
        /// The bus's clock when the snapshot was taken, as an event's
        /// `tsMs`.
        ts_ms: crate::Millis,
        /// The core's state (`status`), boxed: the events' messages, the
        /// most frequent, stay small.
        status: Box<CoreStatus>,
        /// The open conversation, its running turn and the text it has
        /// answered so far included; `None` when the core has none.
        session: Option<Session>,
    },
    /// The bus's next events, in `seq` order.
    Events {
        /// The events, oldest first.
        events: Vec<EventEnvelope>,
    },
}

#[cfg(test)]
mod tests {
    use super::{EventEnvelope, Feed};
    use crate::event::Event;

    #[test]
    fn events_go_on_the_wire_tagged_by_kind() {
        let feed = Feed::Events {
            events: vec![EventEnvelope {
                seq: 3,
                ts_ms: crate::Millis::new(40),
                turn_id: None,
                event: Event::VoiceOutput { enabled: true },
            }],
        };
        let json = serde_json::to_value(&feed).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "kind": "events",
                "events": [{
                    "seq": 3,
                    "tsMs": 40,
                    "turnId": null,
                    "event": { "type": "voice.output", "enabled": true }
                }]
            })
        );
        assert_eq!(serde_json::from_value::<Feed>(json).unwrap(), feed);
    }

    #[test]
    fn a_message_with_an_unknown_field_is_refused() {
        let json = serde_json::json!({ "kind": "events", "events": [], "extra": 1 });
        assert!(serde_json::from_value::<Feed>(json).is_err());
    }
}
