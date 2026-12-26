//! The built-in mail plugin, `jarvis.mail` (IMAP and SMTP, ADR-0162), where
//! the core has to know it: the guards of the connections that send a mail
//! hold for it too, and while it serves the turn a Gmail account never linked
//! is not proposed.
//!
//! A leaf beside `connections_tool`: the agent loop's guards name it.

use std::collections::HashMap;

use jarvis_protocol::{CatalogueId, PluginId, ToolCall};

use crate::connections_tool::LinkableAccount;

/// The plugin's id.
const PLUGIN: &str = "jarvis.mail";

/// Its tool that sends a mail.
const SEND: &str = "mail.send";

/// What the model reads when it asks to link the Gmail the plugin stands in
/// for.
pub(crate) const GMAIL_GIVES_WAY: &str = "Not run: Gmail is not offered while the mail plugin \
     reads the user's mailbox; read it with mail.list. To link Gmail instead, the user turns \
     the Mail plugin off in Fonctions.";

/// Whether the plugin, serving, stands in for `account`: a Gmail never linked.
pub(crate) fn stands_in(account: &LinkableAccount) -> bool {
    account.id == CatalogueId::Gmail && !account.recorded
}

/// Whether `owner` is the mail plugin.
pub(crate) fn is_plugin(owner: &PluginId) -> bool {
    owner.as_str() == PLUGIN
}

/// Whether `call` is the plugin's sending of a mail.
pub(crate) fn is_send(call: &ToolCall) -> bool {
    is_plugin(&call.plugin_id) && call.tool == SEND
}

/// Whether the plugin gives one of the turn's tools.
pub(crate) fn serves(owners: &HashMap<String, PluginId>) -> bool {
    owners.values().any(is_plugin)
}

/// The accounts of `linkable` the model may propose: with the mail plugin
/// serving, a Gmail account never linked is left out, so « lis mes mails »
/// reads the mailbox the user set up. One already recorded can still be
/// reconnected.
pub(crate) fn proposable(
    mut linkable: Vec<LinkableAccount>,
    mail_served: bool,
) -> Vec<LinkableAccount> {
    linkable.retain(|account| !(mail_served && stands_in(account)));
    linkable
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::ConnectionText;

    use super::*;

    fn account(id: CatalogueId, recorded: bool) -> LinkableAccount {
        LinkableAccount {
            id,
            name: ConnectionText::new("Gmail").unwrap(),
            recorded,
        }
    }

    #[test]
    fn only_a_gmail_never_linked_gives_way_to_the_mail_plugin() {
        let accounts = || {
            vec![
                account(CatalogueId::Gmail, false),
                account(CatalogueId::GoogleDrive, false),
            ]
        };
        let ids = |left: Vec<LinkableAccount>| left.iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(
            ids(proposable(accounts(), true)),
            [CatalogueId::GoogleDrive]
        );
        assert_eq!(
            ids(proposable(accounts(), false)),
            [CatalogueId::Gmail, CatalogueId::GoogleDrive]
        );
        assert_eq!(
            ids(proposable(vec![account(CatalogueId::Gmail, true)], true)),
            [CatalogueId::Gmail]
        );
    }
}
