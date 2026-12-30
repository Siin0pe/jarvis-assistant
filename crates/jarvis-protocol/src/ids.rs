//! Identifiers. Plain strings on the wire: random IDs never go through
//! JSON numbers (ADR-0006). The core generates them (UUID v7).

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! string_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
        #[ts(export)]
        pub struct $name(String);

        impl $name {
            /// Wraps an existing identifier.
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            /// The identifier as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

string_id!(
    /// A conversation.
    SessionId
);
string_id!(
    /// One request and its answer inside a session.
    TurnId
);
string_id!(
    /// One tool call inside a turn.
    ToolCallId
);
string_id!(
    /// The tool calls of one model response, announced and validated together.
    PlanId
);
string_id!(
    /// A built-in plugin, for example `jarvis.files`.
    PluginId
);
string_id!(
    /// One popup shown by a plugin (`popup.shown`, `popup.close`).
    PopupId
);
string_id!(
    /// A model profile, by its name (`profile.select`).
    ModelProfileId
);
string_id!(
    /// A long-term memory item.
    MemoryId
);

string_id!(
    /// A notice shown to the user.
    NoticeId
);
string_id!(
    /// A connection to an MCP server online (ADR-0102), drawn by the core
    /// when the user adds it.
    ConnectionId
);
string_id!(
    /// A server or service of the catalogue, for example `google_calendar`.
    CatalogueId
);

#[cfg(test)]
mod tests {
    use super::{SessionId, TurnId};

    #[test]
    fn an_id_keeps_the_text_it_was_given() {
        let id = SessionId::new("session-1");
        assert_eq!(id.as_str(), "session-1");
    }

    #[test]
    fn an_id_is_its_text_on_the_wire_and_when_displayed() {
        let id = TurnId::new("turn-1");
        assert_eq!(id.to_string(), "turn-1");
        assert_eq!(
            serde_json::to_value(&id).unwrap(),
            serde_json::json!("turn-1")
        );
        assert_eq!(
            serde_json::from_value::<TurnId>(serde_json::json!("turn-1")).unwrap(),
            id
        );
    }
}
