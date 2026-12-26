//! The user's connections and the accounts they can link, as the prompt says
//! them.

use super::*;

/// The accounts of the catalogue, none linked.
pub(super) fn every_account() -> [LinkableAccount; 6] {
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
    ]
}

#[test]
fn the_prompt_says_there_is_no_connection_when_the_user_has_none() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[], &[]).unwrap();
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
    };
    let prompt = system_prompt(
        &context(),
        &[],
        &[],
        &[],
        &[known("Gmail", true), known("Google Agenda", false)],
        &[],
    )
    .unwrap();
    assert!(
        prompt.contains(&format!(
            "{CONNECTIONS}\n- Gmail (connected)\n- Google Agenda (not connected)\n{CONNECTIONS_RULE}{CONNECTED_RULE}"
        )),
        "{prompt}"
    );
    let none = system_prompt(&context(), &[], &[], &[], &[known("Gmail", false)], &[]).unwrap();
    assert!(!none.contains(CONNECTED_RULE), "{none}");
}

#[test]
fn the_prompt_offers_the_accounts_the_user_can_link() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[], &every_account()).unwrap();
    assert!(
        prompt.contains(&format!(
            "{LINKABLE}Google Agenda, Gmail, Google Drive, Google Sheets, Google Docs, Google Slides{LINKABLE_RULE}"
        )),
        "{prompt}"
    );
    assert!(
        LINKABLE_RULE.contains(crate::account_tool::CONNECTIONS_LINK),
        "the line names the tool that links one"
    );

    let none = system_prompt(&context(), &[], &[], &[], &[], &[]).unwrap();
    assert!(!none.contains(LINKABLE), "{none}");
}
