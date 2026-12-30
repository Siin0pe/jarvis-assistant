//! English phrases and hesitations of the direct commands.

use super::command::DirectCommand;

/// Each command's English phrases.
pub(super) const PHRASES: &[(DirectCommand, &[&str])] = &[
    (
        DirectCommand::CloseFollowUp,
        &["thanks", "thank you", "that's all", "never mind"],
    ),
    (DirectCommand::EndSession, &["stop listening", "goodbye"]),
    (DirectCommand::Repeat, &["repeat"]),
    (DirectCommand::Shorter, &["shorter"]),
    (DirectCommand::Yes, &["yes"]),
    (DirectCommand::No, &["no"]),
    (
        DirectCommand::NewConversation,
        &["new conversation", "start over"],
    ),
    (DirectCommand::MuteVoice, &["text only", "mute your voice"]),
    (DirectCommand::UnmuteVoice, &["speak again", "voice on"]),
    (DirectCommand::Relaunch, &["yes restart it", "restart it"]),
    (DirectCommand::Presence, &["are you there"]),
];

/// Sounds of someone who hesitates, in English.
pub(super) const HESITATIONS: &[&str] = &["uh", "um"];
