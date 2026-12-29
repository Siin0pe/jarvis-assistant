//! The one rule the core holds for a mail plugin (ADR-0162, ADR-0189): while
//! one serves the turn, a mailbox never linked is not proposed. A plugin is one for
//! this when a tool of its declares `mail`; no id or tool name says it.
//!
//! A leaf beside `connections_tool`: the agent loop names it.

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, CatalogueId, MailUse, PluginId};

use crate::connections_tool::LinkableAccount;

/// What the model reads when it asks to link a mailbox a mail plugin stands in
/// for.
pub(crate) const MAILBOX_GIVES_WAY: &str = "Not run: this mailbox is not offered while another \
     mail function is on; use its tools for the user's mails. To link this one instead, the user \
     turns that function off in Fonctions.";

/// Whether a mail plugin, serving, stands in for `account`: a mailbox never
/// linked.
pub(crate) fn stands_in(account: &LinkableAccount) -> bool {
    matches!(account.id, CatalogueId::Gmail | CatalogueId::Outlook) && !account.recorded
}

/// Whether one of the turn's `tools` is a plugin's that declares `mail`. A
/// connection's does not count: Gmail's own would hide Gmail.
pub(crate) fn serves<'a>(
    tools: impl IntoIterator<Item = (&'a PluginId, &'a str)>,
    mail: impl Fn(&PluginId, &str) -> Option<MailUse>,
) -> bool {
    tools.into_iter().any(|(owner, tool)| {
        !owner.as_str().starts_with(CONNECTION_OWNER_PREFIX) && mail(owner, tool).is_some()
    })
}

/// The accounts of `linkable` the model may propose: with a mail plugin
/// serving, a mailbox never linked is left out, so « lis mes mails »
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
    fn a_plugin_that_declares_mail_serves_whatever_its_name() {
        let mail = |_: &PluginId, tool: &str| (tool == "post.read").then_some(MailUse::Reads);
        for (owner, tool, expected) in [
            ("acme.post", "post.read", true),
            ("acme.post", "post.stamp", false),
            ("mcp:gmail", "post.read", false),
        ] {
            let owner = PluginId::new(owner);
            assert_eq!(serves([(&owner, tool)], mail), expected, "{owner:?} {tool}");
        }
    }

    #[test]
    fn only_a_mailbox_never_linked_gives_way_to_the_mail_plugin() {
        let accounts = || {
            vec![
                account(CatalogueId::Gmail, false),
                account(CatalogueId::Outlook, false),
                account(CatalogueId::OutlookCalendar, false),
                account(CatalogueId::GoogleDrive, false),
            ]
        };
        let ids = |left: Vec<LinkableAccount>| left.iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(
            ids(proposable(accounts(), true)),
            [CatalogueId::OutlookCalendar, CatalogueId::GoogleDrive]
        );
        assert_eq!(
            ids(proposable(accounts(), false)),
            [
                CatalogueId::Gmail,
                CatalogueId::Outlook,
                CatalogueId::OutlookCalendar,
                CatalogueId::GoogleDrive
            ]
        );
        assert_eq!(
            ids(proposable(vec![account(CatalogueId::Gmail, true)], true)),
            [CatalogueId::Gmail]
        );
    }
}
