//! English phrases and hesitations of the direct commands.

use super::command::DirectCommand;

/// Each command's English phrases.
pub(super) const PHRASES: &[(DirectCommand, &[&str])] =
    &[(DirectCommand::Yes, &["yes"]), (DirectCommand::No, &["no"])];

/// Sounds of someone who hesitates, in English.
pub(super) const HESITATIONS: &[&str] = &["uh", "um"];
