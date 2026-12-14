//! What the permission gate decides for a tool call, and why a tool asks
//! for the user's validation (ADR-0007, ADR-0028). A leaf: the tool calls
//! (`tool`), the tools' policies (`plugin`) and the gate's settings
//! (`permission`) all speak this vocabulary, and it imports none of them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the `PermissionGate` decides for a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Decision {
    /// Runs without confirmation.
    Allow,
    /// Refused: Jarvis's own data folder, a rule, or a path the gate could
    /// not check.
    Deny,
    /// Needs the user's confirmation on a card.
    Ask,
}

/// Why a call needs confirmation. A tool that has one asks by default
/// (« Demander »), and the user may set it to « Toujours » or « Jamais »
/// like any other (ADR-0084), except where a variant says it is asked each
/// time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PermissionReason {
    /// A file deletion.
    DeleteFile,
    /// A system command.
    SystemCommand,
    /// Sending a mail (EF-20).
    SendMail,
    /// Inviting other people.
    Invite,
    /// A change to a Word, `PowerPoint` or Excel document (EF-18), or to the
    /// text the user selected in any application (EF-22).
    EditDocument,
    /// A path in a protected folder (ADR-0028), or a change to a
    /// folder that holds one (ADR-0054): asked whatever the tool's
    /// permission and the rules allow, and for this access only. The card
    /// offers no « always »:
    /// lasting access is given by taking the folder off the list, in the
    /// settings.
    ProtectedFolder,
    /// A setting about privacy, data sent online, or listening and stopping
    /// (ADR-0055), changed by the model with `settings.set`, a plugin the
    /// user left off, turned on with `plugins.enable` (ADR-0099), or a
    /// connection added with `connections.add` (ADR-0103): asked each time,
    /// whatever the tool's permission.
    SensitiveSetting,
    /// A tool of a connection (ADR-0102): it acts on an account online, and
    /// what its server says it does is not trusted.
    OnlineService,
}

impl PermissionReason {
    /// Whether the call is asked each time and the user's « oui » holds for
    /// it only: it is asked whatever the tool's permission and the rules
    /// allow, the card offers no « always » and the gate adds no rule.
    #[must_use]
    pub const fn this_time_only(self) -> bool {
        matches!(self, Self::ProtectedFolder | Self::SensitiveSetting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_protected_folder_or_a_sensitive_setting_counts_once() {
        assert!(PermissionReason::ProtectedFolder.this_time_only());
        assert!(PermissionReason::SensitiveSetting.this_time_only());
        for reason in [
            PermissionReason::SendMail,
            PermissionReason::DeleteFile,
            PermissionReason::SystemCommand,
            PermissionReason::Invite,
            PermissionReason::EditDocument,
            PermissionReason::OnlineService,
        ] {
            assert!(!reason.this_time_only(), "{reason:?}");
        }
    }
}
