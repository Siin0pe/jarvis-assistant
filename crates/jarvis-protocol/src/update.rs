//! Progress of the update of Jarvis (spec §6.8, EF-17).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where the update of Jarvis stands (§6.8). Downloaded in the background,
/// installed at restart, never during a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "phase",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum UpdateState {
    /// Nothing to install.
    UpToDate {
        /// Last check, in milliseconds since the Unix epoch.
        checked_at_ms: Option<u64>,
    },
    /// Checking.
    Checking,
    /// A version is downloading.
    Downloading {
        /// The new version.
        version: String,
        /// Bytes downloaded.
        done_bytes: u64,
        /// Size, when known.
        total_bytes: Option<u64>,
    },
    /// Downloaded and verified: installed at the next restart, or now by
    /// `update.install`.
    Ready {
        /// The new version.
        version: String,
        /// Release notes, Markdown.
        notes: String,
    },
    /// Just installed: sent once, at the first start of the new version,
    /// so the HUD shows the notes.
    Installed {
        /// The installed version.
        version: String,
        /// Release notes, Markdown.
        notes: String,
    },
    /// The check or the download failed; retried at the next check.
    Failed {
        /// What went wrong.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_state_says_its_phase() {
        assert_eq!(
            serde_json::to_value(UpdateState::Downloading {
                version: "1.2.0".into(),
                done_bytes: 1,
                total_bytes: None,
            })
            .unwrap(),
            serde_json::json!({
                "phase": "downloading",
                "version": "1.2.0",
                "doneBytes": 1,
                "totalBytes": null,
            })
        );
    }
}
