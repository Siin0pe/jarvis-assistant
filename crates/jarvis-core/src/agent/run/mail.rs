//! What a turn's tools did for a mail, against what its answer says: a mail
//! said sent or written that no tool sent or wrote is corrected before the
//! turn ends (JAR-489). The answer is not asked again: its tools ran, and a
//! second try could run them twice.

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, CORE_PLUGIN, Lang, ToolCall};

use super::super::claims::MailClaim;
use crate::mail_plugin;

/// The most a turn's successful calls did for a mail, least first.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum MailWork {
    /// No tool ran, or only the core's, which touch no mail.
    #[default]
    Nothing,
    /// A plugin's tool: it may have filled a mail template; only the mail
    /// plugin's sends.
    Plugin,
    /// A connection's tool, or the mail plugin's reading: it may have read a
    /// mail already sent.
    Connection,
    /// A connection wrote a draft.
    Draft,
    /// A connection or the mail plugin sent a mail.
    Sent,
}

impl MailWork {
    /// What `call`, once it succeeded, did for a mail. A connection's tools
    /// are known by their names only (`create_draft`, `send_message`).
    pub(super) fn of(call: &ToolCall) -> Self {
        let owner = call.plugin_id.as_str();
        if owner == CORE_PLUGIN {
            return Self::Nothing;
        }
        if mail_plugin::is_plugin(&call.plugin_id) {
            return if mail_plugin::is_send(call) {
                Self::Sent
            } else {
                Self::Connection
            };
        }
        if !owner.starts_with(CONNECTION_OWNER_PREFIX) {
            return Self::Plugin;
        }
        let name = call.tool.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if has(&["send", "reply", "forward"]) {
            Self::Sent
        } else if has(&["create_draft", "update_draft"]) {
            Self::Draft
        } else {
            Self::Connection
        }
    }

    /// What to say after an answer that made `claim`, in `lang`; `None` when
    /// the turn's tools may back it. `linked` is whether a connection is
    /// connected: without one, the user learns where to link a mailbox.
    pub(super) fn correction(self, claim: MailClaim, lang: Lang, linked: bool) -> Option<String> {
        let said = match (claim, self, lang) {
            (MailClaim::Sent, Self::Connection | Self::Sent, _) => return None,
            (MailClaim::Written, work, _) if work != Self::Nothing => return None,
            (MailClaim::Sent, Self::Draft, Lang::Fr) => {
                "Je corrige : c'est un brouillon, il n'est pas envoyé."
            }
            (MailClaim::Sent, Self::Draft, Lang::En) => {
                "Correction: it is a draft, it is not sent."
            }
            (MailClaim::Sent, _, Lang::Fr) => "Je corrige : aucun mail n'a été envoyé.",
            (MailClaim::Sent, _, Lang::En) => "Correction: no e-mail was sent.",
            (MailClaim::Written, _, Lang::Fr) => "Je corrige : aucun mail n'a été créé.",
            (MailClaim::Written, _, Lang::En) => "Correction: no e-mail was created.",
        };
        let hint = match lang {
            _ if linked || self == Self::Draft => "",
            Lang::Fr => " Lie d'abord ta boîte mail dans « Fonctions ».",
            Lang::En => " Link your mailbox in Functions first.",
        };
        Some(format!("\n{said}{hint}"))
    }
}
