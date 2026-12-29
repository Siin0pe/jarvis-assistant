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
    /// A deletion of one file, or of one empty folder.
    DeleteFile,
    /// A deletion of a folder and of everything it holds (ADR-0130): the gate
    /// gives this reason, in place of [`DeleteFile`](Self::DeleteFile), to a
    /// call on a folder that is not empty. Asked each time, whatever the
    /// tool's permission.
    DeleteFolder,
    /// A deletion of the user's data that is not a file: a reminder
    /// cancelled, a mail template removed (ADR-0112).
    DeleteData,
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
    /// connection added with `connections.add` (ADR-0105) or linked with
    /// `connections.link` (ADR-0134): asked each time, whatever the tool's
    /// permission.
    SensitiveSetting,
    /// A tool of a connection (ADR-0102): it acts on an account online, and
    /// what its server says it does is not trusted.
    OnlineService,
    /// A tool of a connection that may not be taken back, judged by its server
    /// and its name (ADR-0122): a text read online may have asked for it, so
    /// it is asked each time, whatever the tool's permission.
    OnlineIrreversible,
    /// Asking an open window to close (ADR-0149): it stays on the computer,
    /// asks by default, and the user may set it to « Toujours » in
    /// « Fonctions ».
    CloseWindow,
    /// Writing a formula to a spreadsheet cell: a formula can reach the
    /// network (`WEBSERVICE`), so it is asked each time, whatever the tool's
    /// permission, and does not stay on the computer.
    WriteFormula,
    /// A change acting on an object by an identifier read only in an earlier
    /// request (ADR-0184): asked each time, whatever the tool's permission,
    /// with no « always », so the user confirms which object is changed.
    EarlierId,
}

impl PermissionReason {
    /// Whether the call is asked each time and the user's « oui » holds for
    /// it only: it is asked whatever the tool's permission and the rules
    /// allow, the card offers no « always » and the gate adds no rule.
    #[must_use]
    pub const fn this_time_only(self) -> bool {
        matches!(
            self,
            Self::SendMail
                | Self::DeleteFolder
                | Self::ProtectedFolder
                | Self::SensitiveSetting
                | Self::OnlineIrreversible
                | Self::WriteFormula
                | Self::EarlierId
        )
    }

    /// Whether the step stays on the computer: it sends nothing to a person
    /// or a service online. A system command can reach the network, and a
    /// sensitive setting can send data online or turn on a plugin: neither
    /// stays (ADR-0106).
    #[must_use]
    pub const fn stays_on_the_computer(self) -> bool {
        match self {
            Self::DeleteFile
            | Self::DeleteFolder
            | Self::DeleteData
            | Self::EditDocument
            | Self::ProtectedFolder
            | Self::CloseWindow
            | Self::EarlierId => true,
            Self::SystemCommand
            | Self::SendMail
            | Self::Invite
            | Self::SensitiveSetting
            | Self::OnlineService
            | Self::OnlineIrreversible
            | Self::WriteFormula => false,
        }
    }

    /// Whether the call deletes something: « oui, supprime-le » answers its
    /// card, as « oui » does (ADR-0157).
    #[must_use]
    pub const fn deletes(self) -> bool {
        match self {
            Self::DeleteFile | Self::DeleteFolder | Self::DeleteData => true,
            Self::SystemCommand
            | Self::SendMail
            | Self::Invite
            | Self::EditDocument
            | Self::ProtectedFolder
            | Self::CloseWindow
            | Self::SensitiveSetting
            | Self::OnlineService
            | Self::OnlineIrreversible
            | Self::WriteFormula
            | Self::EarlierId => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PermissionReason;

    #[test]
    fn only_a_filled_or_protected_folder_a_sensitive_setting_or_a_sending_counts_once() {
        assert!(PermissionReason::SendMail.this_time_only());
        assert!(PermissionReason::DeleteFolder.this_time_only());
        assert!(PermissionReason::OnlineIrreversible.this_time_only());
        assert!(PermissionReason::ProtectedFolder.this_time_only());
        assert!(PermissionReason::SensitiveSetting.this_time_only());
        assert!(PermissionReason::WriteFormula.this_time_only());
        assert!(PermissionReason::EarlierId.this_time_only());
        for reason in [
            PermissionReason::DeleteFile,
            PermissionReason::DeleteData,
            PermissionReason::SystemCommand,
            PermissionReason::Invite,
            PermissionReason::EditDocument,
            PermissionReason::OnlineService,
            PermissionReason::CloseWindow,
        ] {
            assert!(!reason.this_time_only(), "{reason:?}");
        }
    }

    #[test]
    fn a_step_that_sends_something_out_does_not_stay_on_the_computer() {
        for reason in [
            PermissionReason::DeleteFile,
            PermissionReason::DeleteFolder,
            PermissionReason::DeleteData,
            PermissionReason::EditDocument,
            PermissionReason::ProtectedFolder,
            PermissionReason::CloseWindow,
            PermissionReason::EarlierId,
        ] {
            assert!(reason.stays_on_the_computer(), "{reason:?}");
        }
        for reason in [
            PermissionReason::SystemCommand,
            PermissionReason::SendMail,
            PermissionReason::Invite,
            PermissionReason::SensitiveSetting,
            PermissionReason::OnlineService,
            PermissionReason::OnlineIrreversible,
            PermissionReason::WriteFormula,
        ] {
            assert!(!reason.stays_on_the_computer(), "{reason:?}");
        }
    }
}
