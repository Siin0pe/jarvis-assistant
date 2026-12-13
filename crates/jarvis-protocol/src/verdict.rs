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

/// Why a call needs confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PermissionReason {
    /// A file deletion.
    DeleteFile,
    /// A system command.
    SystemCommand,
    /// Sending a mail (EF-20): asked in every
    /// [`ValidationMode`](crate::permission::ValidationMode), whatever the
    /// rules allow, for this mail only. The card offers no « always »: a
    /// mail leaves only on the user's « oui » to that mail.
    SendMail,
    /// Inviting other people.
    Invite,
    /// A change to a Word, `PowerPoint` or Excel document (EF-18), or to the
    /// text the user selected in any application (EF-22). Asked in the
    /// default `sensitive` validation level, so a model never rewrites a
    /// document or a selection without the user's « oui ».
    EditDocument,
    /// Mails moved between folders of the mailbox, or moved back (a sort
    /// and its undo): asked in the default `sensitive` validation level, so
    /// the model never rearranges the mailbox without the user's « oui ».
    MoveMail,
    /// A path in a protected folder (ADR-0028), or a change to a
    /// folder that holds one (ADR-0054): asked in every
    /// [`ValidationMode`](crate::permission::ValidationMode), whatever the
    /// rules allow, and for this access only. The card offers no « always »:
    /// lasting access is given by taking the folder off the list, in the
    /// settings.
    ProtectedFolder,
    /// A setting about privacy, data sent online, or listening and stopping
    /// (ADR-0055), changed by the model with `settings.set`: asked
    /// in every
    /// [`ValidationMode`](crate::permission::ValidationMode), each time.
    SensitiveSetting,
}

impl PermissionReason {
    /// Whether the call is asked each time and the user's « oui » holds for
    /// it only: it is asked in every validation mode, whatever a rule
    /// allows, the card offers no « always » and the gate adds no rule.
    #[must_use]
    pub const fn this_time_only(self) -> bool {
        matches!(
            self,
            Self::ProtectedFolder | Self::SensitiveSetting | Self::SendMail
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_protected_folder_a_sensitive_setting_or_a_mail_sent_counts_once() {
        assert!(PermissionReason::ProtectedFolder.this_time_only());
        assert!(PermissionReason::SensitiveSetting.this_time_only());
        assert!(PermissionReason::SendMail.this_time_only());
        for reason in [
            PermissionReason::DeleteFile,
            PermissionReason::SystemCommand,
            PermissionReason::Invite,
            PermissionReason::EditDocument,
            PermissionReason::MoveMail,
        ] {
            assert!(!reason.this_time_only(), "{reason:?}");
        }
    }
}
