//! What a turn's tools did for a mail, against what its answer says: a mail
//! said sent or written that no tool sent or wrote is corrected before the
//! turn ends (JAR-489). The answer is not asked again: its tools ran, and a
//! second try could run them twice.

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, CORE_PLUGIN, Lang, MailUse, ToolCall};

use super::super::claims::MailClaim;
use crate::messages;

/// The most a turn's successful calls did for a mail, least first.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum MailWork {
    /// No tool ran, or only the core's, which touch no mail.
    #[default]
    Nothing,
    /// A plugin's tool that declares no mail: it may have filled a mail
    /// template.
    Plugin,
    /// A connection's tool, or one that reads mails: it may have read a mail
    /// already sent.
    Connection,
    /// A tool wrote a draft.
    Draft,
    /// A tool sent a mail.
    Sent,
}

impl MailWork {
    /// What `call`, once it succeeded, did for a mail, its tool declaring
    /// `declared`.
    pub(super) fn of(call: &ToolCall, declared: Option<MailUse>) -> Self {
        let owner = call.plugin_id.as_str();
        if owner == CORE_PLUGIN {
            return Self::Nothing;
        }
        match declared {
            Some(MailUse::Sends) => Self::Sent,
            Some(MailUse::Drafts) => Self::Draft,
            Some(MailUse::Reads) => Self::Connection,
            None if owner.starts_with(CONNECTION_OWNER_PREFIX) => Self::Connection,
            None => Self::Plugin,
        }
    }

    /// What to say after an answer that made `claim`, in `lang`; `None` when
    /// the turn's tools may back it. `linked` is whether a connection is
    /// connected: without one, the user learns where to link a mailbox.
    pub(super) fn correction(self, claim: MailClaim, lang: Lang, linked: bool) -> Option<String> {
        let said = match (claim, self) {
            (MailClaim::Sent, Self::Connection | Self::Sent) => return None,
            (MailClaim::Written, work) if work != Self::Nothing => return None,
            (MailClaim::Sent, Self::Draft) => messages::mail_correction_draft(lang),
            (MailClaim::Sent, _) => messages::mail_correction_not_sent(lang),
            (MailClaim::Written, _) => messages::mail_correction_not_written(lang),
        };
        if linked || self == Self::Draft {
            return Some(format!("\n{said}"));
        }
        Some(format!("\n{said} {}", messages::mail_link_hint(lang)))
    }
}
