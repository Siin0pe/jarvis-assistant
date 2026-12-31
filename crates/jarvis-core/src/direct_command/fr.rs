//! French phrases and hesitations of the direct commands.

use super::command::DirectCommand;

/// Each command's French phrases.
pub(super) const PHRASES: &[(DirectCommand, &[&str])] = &[
    (DirectCommand::Yes, &["oui"]),
    (DirectCommand::No, &["non"]),
];

/// Sounds of someone who hesitates, in French.
pub(super) const HESITATIONS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "hm", "mmh", "mh", "mm", "bah", "ben",
];
