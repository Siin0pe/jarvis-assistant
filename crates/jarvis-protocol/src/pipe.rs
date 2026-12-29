//! The named pipe between the core and the CLI: one [`PipeFrame`] JSON value
//! per line. Each side first sends `hello`; when the versions differ the core
//! answers a `reply` with id 0 and `rejected { version_mismatch }`, then
//! closes. The client then sends `request`s with increasing ids; the core
//! answers each with a `reply` carrying the same id, and sends `event`s as
//! they happen.

use serde::{Deserialize, Serialize};

use crate::PROTOCOL_VERSION;
use crate::command::{Command, CommandError, CommandOutcome};
use crate::event::EventEnvelope;

/// One line on the named pipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
// Unknown fields are refused (ADR-0007 §6); every variant has fields, so
// serde applies `deny_unknown_fields` to all of them.
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PipeFrame {
    /// First frame, both directions.
    Hello {
        /// [`PROTOCOL_VERSION`] of the sender.
        protocol_version: u32,
    },
    /// Client to core.
    Request {
        /// Chosen by the client, increasing from 1.
        id: u32,
        /// The command.
        command: Command,
    },
    /// Core to client: the answer to the request with the same id.
    Reply {
        /// The request's id, 0 for a refused `hello`.
        id: u32,
        /// The answer.
        outcome: CommandOutcome,
    },
    /// Core to client.
    Event {
        /// The event.
        envelope: EventEnvelope,
    },
}

/// First message on a named pipe connection, in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hello {
    /// [`PROTOCOL_VERSION`] of the sender.
    pub protocol_version: u32,
}

impl Default for Hello {
    fn default() -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
        }
    }
}

/// Checks a peer's [`Hello`] against this build.
///
/// # Errors
///
/// [`CommandError::VersionMismatch`] when the peer speaks another
/// [`PROTOCOL_VERSION`].
pub fn check_version(peer: Hello) -> Result<(), CommandError> {
    if peer.protocol_version == PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(CommandError::VersionMismatch {
            expected: PROTOCOL_VERSION,
            got: peer.protocol_version,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{CommandError, Hello, PROTOCOL_VERSION, check_version};

    #[test]
    fn a_hello_announces_this_builds_version() {
        assert_eq!(Hello::default().protocol_version, PROTOCOL_VERSION);
    }

    #[test]
    fn a_version_mismatch_names_both_versions() {
        let refused = check_version(Hello {
            protocol_version: PROTOCOL_VERSION + 1,
        });
        assert_eq!(
            refused,
            Err(CommandError::VersionMismatch {
                expected: PROTOCOL_VERSION,
                got: PROTOCOL_VERSION + 1,
            })
        );
    }
}
