//! The user's connections and the accounts they can link, as the prompt says
//! them.

use super::*;

/// The accounts of the catalogue, none linked.
pub(super) fn every_account() -> [LinkableAccount; 8] {
    let account = |id, name: &str| LinkableAccount {
        id,
        name: jarvis_protocol::ConnectionText::new(name).unwrap(),
        recorded: false,
    };
    [
        account(
            jarvis_protocol::CatalogueId::GoogleCalendar,
            "Google Agenda",
        ),
        account(jarvis_protocol::CatalogueId::Gmail, "Gmail"),
        account(jarvis_protocol::CatalogueId::GoogleDrive, "Google Drive"),
        account(jarvis_protocol::CatalogueId::GoogleSheets, "Google Sheets"),
        account(jarvis_protocol::CatalogueId::GoogleDocs, "Google Docs"),
        account(jarvis_protocol::CatalogueId::GoogleSlides, "Google Slides"),
        account(jarvis_protocol::CatalogueId::Outlook, "Outlook"),
        account(
            jarvis_protocol::CatalogueId::OutlookCalendar,
            "Agenda Outlook",
        ),
    ]
}

#[test]
fn the_prompt_says_there_is_no_connection_when_the_user_has_none() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]);
    assert!(
        prompt.contains(&format!("{CONNECTIONS}none.\n{CONNECTIONS_RULE}")),
        "{prompt}"
    );
}

#[test]
fn the_prompt_names_each_connection_and_whether_it_is_connected() {
    let known = |name: &str, connected| KnownConnection {
        name: jarvis_protocol::ConnectionText::new(name).unwrap(),
        connected,
        account: None,
    };
    let prompt = system_prompt(
        &context(),
        &[],
        &[],
        &[known("Gmail", true), known("Google Agenda", false)],
        &[],
    );
    assert!(
        prompt.contains(&format!(
            "{CONNECTIONS}\n- Gmail (connected)\n- Google Agenda (not connected)\n{CONNECTIONS_RULE}{CONNECTED_RULE}"
        )),
        "{prompt}"
    );
    let none = system_prompt(&context(), &[], &[], &[known("Gmail", false)], &[]);
    assert!(!none.contains(CONNECTED_RULE), "{none}");
    assert_eq!(
        CONNECTED_RULE,
        "A request about a connected account goes to that account's own tools; when they are \
         not offered yet, load them first with tools.load.\n"
    );
}

#[test]
fn the_prompt_gives_the_address_of_a_connected_account_only() {
    let known = |connected| KnownConnection {
        name: jarvis_protocol::ConnectionText::new("Gmail").unwrap(),
        connected,
        account: jarvis_protocol::AccountAddress::parse("me@example.com"),
    };
    let prompt = system_prompt(&context(), &[], &[], &[known(true)], &[]);
    assert!(
        prompt.contains("- Gmail (connected, the user's own address: me@example.com)\n"),
        "{prompt}"
    );
    let off = system_prompt(&context(), &[], &[], &[known(false)], &[]);
    assert!(!off.contains("me@example.com"), "{off}");
}

#[test]
fn the_prompt_offers_the_accounts_the_user_can_link() {
    let prompt = system_prompt(&context(), &[], &[], &[], &every_account());
    assert!(
        prompt.contains(&format!(
            "{LINKABLE}Google Agenda, Gmail, Google Drive, Google Sheets, Google Docs, Google Slides, Outlook, Agenda Outlook{LINKABLE_RULE}"
        )),
        "{prompt}"
    );
    assert!(
        LINKABLE_RULE.contains(crate::account_tool::CONNECTIONS_LINK),
        "the line names the tool that links one"
    );

    let none = system_prompt(&context(), &[], &[], &[], &[]);
    assert!(!none.contains(LINKABLE), "{none}");
}
