//! French phrases and hesitations of the direct commands.

use super::command::DirectCommand;

/// Each command's French phrases.
pub(super) const PHRASES: &[(DirectCommand, &[&str])] = &[
    (
        DirectCommand::CloseFollowUp,
        &["merci", "c'est bon", "c'est tout", "laisse tomber"],
    ),
    (
        DirectCommand::EndSession,
        &["arrête d'écouter", "au revoir"],
    ),
    (DirectCommand::Repeat, &["répète"]),
    (DirectCommand::Shorter, &["plus court"]),
    (DirectCommand::Yes, &["oui"]),
    (DirectCommand::No, &["non"]),
    (
        DirectCommand::NewConversation,
        &["nouvelle conversation", "on recommence"],
    ),
    (
        DirectCommand::MuteVoice,
        &["réponds par écrit", "coupe ta voix", "tais-toi pour de bon"],
    ),
    (DirectCommand::UnmuteVoice, &["reparle", "remets ta voix"]),
    (DirectCommand::Relaunch, &["oui relance-le", "relance-le"]),
    (DirectCommand::Presence, &["es-tu là", "tu es là"]),
];

/// Sounds of someone who hesitates, in French.
pub(super) const HESITATIONS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "hm", "mmh", "mh", "mm", "bah", "ben",
];
