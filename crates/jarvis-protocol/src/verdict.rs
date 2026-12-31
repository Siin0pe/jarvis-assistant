//! What the permission gate decides for a tool call, and the guards of the
//! core it adds to a tool's own effect (ADR-0007, ADR-0028). A leaf: the
//! tool calls (`tool`), the tools' policies (`plugin`) and the gate's
//! settings (`permission`) all speak this vocabulary, and it imports none of
//! them.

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

/// A guard the core adds to a call's own effect: why it asks each time,
/// whatever the tool's declaration and the user's rules. The tool's ordinary
/// confirmation comes from its neutral effect (`ToolEffect`), never from a
/// reason named after a business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PermissionReason {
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
    /// A change acting on an object by an identifier read only in an earlier
    /// request (ADR-0184): asked each time, whatever the tool's permission,
    /// with no « always », so the user confirms which object is changed.
    EarlierId,
}

impl PermissionReason {
    /// Whether the call is asked each time and the user's « oui » holds for
    /// it only: every guard of the core is asked whatever the tool's
    /// permission and the rules allow, the card offers no « always » and the
    /// gate adds no rule.
    #[must_use]
    pub const fn this_time_only(self) -> bool {
        match self {
            Self::ProtectedFolder | Self::SensitiveSetting | Self::EarlierId => true,
        }
    }

    /// Whether the step stays on the computer: it sends nothing to a person
    /// or a service online. A sensitive setting can send data online or turn
    /// on a plugin, so it does not stay (ADR-0106).
    #[must_use]
    pub const fn stays_on_the_computer(self) -> bool {
        match self {
            Self::ProtectedFolder | Self::EarlierId => true,
            Self::SensitiveSetting => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PermissionReason;

    #[test]
    fn every_guard_of_the_core_is_asked_once() {
        for reason in [
            PermissionReason::ProtectedFolder,
            PermissionReason::SensitiveSetting,
            PermissionReason::EarlierId,
        ] {
            assert!(reason.this_time_only(), "{reason:?}");
        }
    }

    #[test]
    fn a_sensitive_setting_does_not_stay_on_the_computer() {
        assert!(PermissionReason::ProtectedFolder.stays_on_the_computer());
        assert!(PermissionReason::EarlierId.stays_on_the_computer());
        assert!(!PermissionReason::SensitiveSetting.stays_on_the_computer());
    }
}
